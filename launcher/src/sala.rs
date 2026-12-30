//! Quem está no quarto. O nosso cliente em Rust conta pelo canal (`canal.rs`), e daqui saem para a tela só nicks e o nome do quarto.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::site::{self, Figurinha};

const JUNTAR_CHEGADAS: Duration = Duration::from_millis(250);
const FIGURINHAS_LEMBRADAS: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pessoa {
    nick: String,
    figurinha: Option<Figurinha>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Retrato {
    /// O jogo está contando o quarto agora.
    lendo: bool,
    dentro: bool,
    quarto: Option<String>,
    pessoas: Vec<Pessoa>,
}

/// O que o jogo conta.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Contado {
    dentro: bool,
    quarto: Option<String>,
    nicks: Vec<String>,
    /// O próprio jogador. Só não vem antes de ele entrar no hotel.
    #[serde(default)]
    pub eu: Option<String>,
    /// Quem a pessoa escondeu no jogo também não aparece na faixa do launcher.
    #[serde(default)]
    escondidos: Vec<String>,
}

#[derive(Default)]
struct Guardado {
    lendo: bool,
    dentro: bool,
    quarto: Option<String>,
    presentes: Vec<String>,
    /// `None`: já perguntamos ao site e a pessoa não tem figurinha para mostrar.
    figurinhas: HashMap<String, Option<Figurinha>>,
    mudou: bool,
}

impl Guardado {
    /// `None`: o jogo fechou ou a pessoa desligou a opção.
    fn aplicar(&mut self, contado: Option<Contado>) {
        if contado.as_ref().is_none_or(|c| !c.dentro || c.quarto != self.quarto) {
            self.figurinhas.retain(|_, f| f.is_some()); // quarto novo: vale perguntar de novo
        }
        self.lendo = contado.is_some();
        (self.dentro, self.quarto, self.presentes) = contado.map_or_else(Default::default, |mut c| {
            c.nicks.retain(|n| !c.escondidos.contains(n));
            (c.dentro, c.quarto, c.nicks)
        });
    }

    fn sem_resposta(&self) -> Vec<String> {
        self.presentes.iter().filter(|n| !self.figurinhas.contains_key(*n)).cloned().collect()
    }

    /// Quem tem figurinha vem primeiro; dentro de cada grupo, a ordem de chegada.
    fn retrato(&self) -> Retrato {
        let mut pessoas: Vec<Pessoa> =
            self.presentes.iter().map(|n| Pessoa { nick: n.clone(), figurinha: self.figurinhas.get(n).cloned().flatten() }).collect();
        pessoas.sort_by_key(|p| p.figurinha.is_none());
        Retrato { lendo: self.lendo, dentro: self.dentro, quarto: self.quarto.clone(), pessoas }
    }
}

#[derive(Default)]
pub struct Sala {
    guardado: Mutex<Guardado>,
    sino: Condvar,
}

impl Sala {
    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.guardado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `None`: ainda não perguntamos ao site. `Some(None)`: a pessoa não tem figurinha para mostrar.
    pub fn figurinha(&self, nick: &str) -> Option<Option<Figurinha>> {
        self.abrir().figurinhas.get(nick).cloned()
    }

    pub fn retrato(&self) -> Retrato {
        self.abrir().retrato()
    }

    /// O que o jogo contou agora. `None`: ele fechou ou a leitura foi desligada.
    pub fn contar(&self, contado: Option<Contado>) {
        let mut g = self.abrir();
        g.aplicar(contado);
        g.mudou = true;
        drop(g);
        self.sino.notify_one();
    }

    /// Leva as mudanças para a tela, juntando as que chegam em rajada, e busca as figurinhas de quem é novo.
    pub fn acompanhar(app: &AppHandle) {
        let app = app.clone();
        std::thread::spawn(move || {
            let sala = app.state::<Sala>();
            loop {
                let g = sala.abrir();
                drop(sala.sino.wait_while(g, |g| !g.mudou).unwrap_or_else(|e| e.into_inner()));
                std::thread::sleep(JUNTAR_CHEGADAS);
                let (retrato, novos) = {
                    let mut g = sala.abrir();
                    g.mudou = false;
                    (g.retrato(), g.sem_resposta())
                };
                let _ = app.emit("sala", retrato);
                if novos.is_empty() {
                    continue;
                }
                let achadas = site::do_quarto(&novos).unwrap_or_default();
                let mut g = sala.abrir();
                if g.figurinhas.len() > FIGURINHAS_LEMBRADAS {
                    g.figurinhas.clear();
                }
                g.figurinhas.extend(novos.into_iter().map(|n| (n, None)));
                let chegou = !achadas.is_empty();
                g.figurinhas.extend(achadas.into_iter().map(|f| (f.nick.clone(), Some(f))));
                g.mudou |= chegou;
            }
        });
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn contado(s: &str) -> Option<Contado> {
        serde_json::from_str(s).ok()
    }

    fn nicks(r: &Retrato) -> Vec<&str> {
        r.pessoas.iter().map(|p| p.nick.as_str()).collect()
    }

    #[test]
    fn o_jogo_conta_quem_esta_no_quarto() {
        let mut g = Guardado::default();
        g.aplicar(contado(r#"{"dentro":true,"quarto":"Cafezinho","nicks":["Lua",",Sol"]}"#));
        assert_eq!((nicks(&g.retrato()), g.retrato().quarto.as_deref()), (vec!["Lua", ",Sol"], Some("Cafezinho")));
        assert!(g.retrato().dentro && g.retrato().lendo);
        g.figurinhas.insert("Lua".into(), None);
        g.aplicar(contado(r#"{"dentro":true,"quarto":"Cafezinho","nicks":["Lua"]}"#));
        assert!(g.sem_resposta().is_empty(), "mesmo quarto: não pergunta de novo");
        g.aplicar(contado(r#"{"dentro":true,"quarto":"Praia","nicks":["Lua"]}"#));
        assert_eq!(g.sem_resposta(), ["Lua"]);
        g.aplicar(contado(r#"{"dentro":true,"quarto":"Praia","nicks":["Lua","Rui"],"escondidos":["Lua"]}"#));
        assert_eq!(nicks(&g.retrato()), ["Rui"], "quem foi escondido no jogo também some daqui");
        g.aplicar(contado(r#"{"dentro":false,"quarto":null,"nicks":[]}"#));
        assert_eq!(g.retrato(), Retrato { lendo: true, ..Retrato::default() }, "fora do quarto, mas ainda lendo");
        g.aplicar(None);
        assert_eq!(g.retrato(), Retrato::default());
    }

    #[test]
    fn quem_tem_figurinha_vem_primeiro() {
        let mut g = Guardado::default();
        g.aplicar(contado(r#"{"dentro":true,"quarto":"Cafezinho","nicks":["Lua",",Sol","Rui"]}"#));
        let figurinha = Figurinha { nick: ",Sol".into(), endereco: "https://r/a.webp".into(), largura: 1, altura: 2 };
        g.figurinhas.insert(",Sol".into(), Some(figurinha));
        g.figurinhas.insert("Lua".into(), None);
        assert_eq!(g.sem_resposta(), ["Rui"]);
        assert_eq!(nicks(&g.retrato()), [",Sol", "Lua", "Rui"]);
    }
}
