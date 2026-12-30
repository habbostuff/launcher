//! O canal entre o launcher e o nosso cliente em Rust, só dentro deste computador: o jogo conta o quarto e faz pedidos (`pedidos.rs`).
//! O que as pessoas falam não passa por aqui: o jogo de quem joga não conta, e o launcher não teria onde pôr.

use std::io::{BufRead, BufReader, Write};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::pedidos::{self, Pedido, Resposta};
use crate::porta::{Ligacao, Porteiro};
use crate::sala::{Contado, Sala};
use crate::{dados, rust};

const PACIENCIA: Duration = Duration::from_secs(2);
/// Quem não é o jogo não faz o launcher girar em falso.
const FOLEGO: Duration = Duration::from_millis(100);

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Linha {
    Sala(Contado),
    #[serde(untagged)]
    Pedido(Pedido),
}

#[derive(Default)]
struct Guardado {
    ligacao: Option<Ligacao>,
    ligado: bool,
}

#[derive(Default)]
pub struct Canal(Mutex<Guardado>);

impl Canal {
    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `false`: linha que não entendemos ou leitura desligada.
    fn receber(&self, linha: &str, sala: &Sala, pedir: &impl Fn(Pedido)) -> bool {
        match serde_json::from_str(linha) {
            Err(_) => false,
            Ok(Linha::Pedido(pedido)) => {
                pedir(pedido);
                true
            }
            Ok(Linha::Sala(contado)) => {
                if let Some(nick) = &contado.eu {
                    pedir(Pedido::Jogando { nick: nick.clone() });
                }
                let ligado = self.abrir().ligado;
                if ligado {
                    sala.contar(Some(contado));
                }
                ligado
            }
        }
    }

    /// Com a leitura desligada o jogo continua ligado, para o retrato e o tocador: o quarto é que é jogado fora.
    fn atender(&self, ligacao: Ligacao, sala: &Sala, pedir: &impl Fn(Pedido)) {
        let _ = ligacao.set_write_timeout(Some(PACIENCIA));
        self.abrir().ligacao = ligacao.try_clone().ok();
        pedir(Pedido::Chegou);
        for linha in BufReader::new(ligacao).lines().map_while(Result::ok).filter(|l| !l.is_empty()) {
            self.receber(&linha, sala, pedir);
        }
        self.abrir().ligacao = None;
        sala.contar(None);
        pedir(Pedido::Foi);
    }

    /// Uma linha para o jogo, inteira de uma vez para não se misturar com outra. Sem jogo, não faz nada.
    pub fn responder(&self, resposta: &Resposta) {
        let ligacao = self.abrir().ligacao.as_ref().and_then(|l| l.try_clone().ok());
        if let (Some(mut l), Ok(linha)) = (ligacao, serde_json::to_string(resposta)) {
            let _ = l.write_all(format!("{linha}\n").as_bytes());
        }
    }

    /// Mudar a opção esquece o quarto. O jogo cai, volta em 1 s e conta o quarto de novo.
    pub fn ligar(&self, ligado: bool) {
        let mut g = self.abrir();
        let ligacao = g.ligacao.take();
        g.ligado = ligado;
        drop(g);
        if let Some(l) = ligacao {
            let _ = l.shutdown(std::net::Shutdown::Both);
        }
    }

    pub fn acompanhar(app: &AppHandle) {
        app.state::<Self>().ligar(dados::ler().ler_quarto);
        let app = app.clone();
        std::thread::spawn(move || {
            let Ok(porteiro) = Porteiro::abrir(&rust::canal()) else { return };
            loop {
                match porteiro.proxima() {
                    Some(ligacao) => app.state::<Self>().atender(ligacao, &app.state::<Sala>(), &|pedido| pedidos::atender(&app, pedido)),
                    None => std::thread::sleep(FOLEGO),
                }
            }
        });
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Read;

    const SALA: &str = r#"{"tipo":"sala","dentro":true,"sala":9,"quarto":"Cafezinho","dono":null,"eu":"Lua","nicks":["Lua",",Sol"]}"#;
    const OUTRA: &str = r#"{"tipo":"outra","id":7,"nick":"Lua"}"#;

    fn nada(_: Pedido) {}

    fn ligado() -> (Canal, Sala) {
        let canal = Canal::default();
        canal.ligar(true);
        (canal, Sala::default())
    }

    fn na_tela(sala: &Sala) -> String {
        serde_json::to_string(&sala.retrato()).expect("json")
    }

    #[test]
    fn a_sala_vai_para_a_tela_e_a_fala_nao_e_nem_entendida() {
        let (canal, sala) = ligado();
        assert!(canal.receber(SALA, &sala, &nada));
        for estranha in [OUTRA, "isto não é json", r#"{"tipo":"novidade"}"#] {
            assert!(!canal.receber(estranha, &sala, &nada), "{estranha}");
        }
        let tela = na_tela(&sala);
        assert!(tela.contains("Cafezinho") && tela.contains(",Sol") && !tela.contains("oi"));
    }

    #[test]
    fn desligar_esquece_o_quarto_e_solta_o_jogo() {
        let (canal, sala) = ligado();
        let (mut jogo, nosso) = crate::porta::par();
        std::thread::scope(|s| {
            let atende = s.spawn(|| canal.atender(nosso, &sala, &nada));
            writeln!(jogo, "{SALA}\n").expect("linhas");
            while !na_tela(&sala).contains("Cafezinho") {
                std::thread::yield_now();
            }
            canal.ligar(false);
            // O jogo manda uma linha vazia de vez em quando: é assim que o Windows percebe que a ligação acabou.
            while !atende.is_finished() {
                let _ = jogo.write_all(b"\n");
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        assert!(matches!(jogo.read(&mut [0; 8]), Ok(0) | Err(_)), "o jogo percebe que caiu");
        assert!(!canal.receber(SALA, &sala, &nada) && !na_tela(&sala).contains("Cafezinho"));
    }

    #[test]
    fn com_a_leitura_desligada_o_jogo_ainda_pede_e_ouve_resposta() {
        let (canal, sala) = (Canal::default(), Sala::default());
        let (mut jogo, nosso) = crate::porta::par();
        let pedidos = Mutex::new(Vec::new());
        let mut resposta = String::new();
        std::thread::scope(|s| {
            let atende = s.spawn(|| canal.atender(nosso, &sala, &|p| pedidos.lock().expect("pedidos").push(p)));
            writeln!(jogo, "{SALA}\n{OUTRA}\n{{\"tipo\":\"tocador\"}}").expect("linhas");
            while pedidos.lock().expect("pedidos").len() < 3 {
                std::thread::yield_now();
            }
            canal.responder(&Resposta::Tocador { aberto: true, altura: 0 });
            BufReader::new(&jogo).read_line(&mut resposta).expect("resposta");
            jogo.shutdown(std::net::Shutdown::Both).expect("fecha");
            atende.join().expect("atendeu");
        });
        assert_eq!(resposta, "{\"tipo\":\"tocador\",\"aberto\":true,\"altura\":0}\n");
        assert_eq!(*pedidos.lock().expect("pedidos"), [Pedido::Chegou, Pedido::Jogando { nick: "Lua".into() }, Pedido::Tocador, Pedido::Foi]);
        assert!(!na_tela(&sala).contains("Cafezinho"), "o quarto foi jogado fora");
    }
}
