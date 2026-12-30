//! A chamada do grupo: uma só para todos, que continua quando a pessoa muda de quarto. Os botões ficam dentro do jogo e o som, na
//! página do launcher (`ui/voz.js`), que não mostra nada. Aqui fica o que a pessoa quer: cada ordem do jogo muda o `Desejo`, a página
//! o cumpre e conta como ficou. O microfone que o jogo mostra é sempre o contado, nunca o pedido.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::canal::Canal;
use crate::moderacao::{Moderacao, Parte};
use crate::pedidos::Resposta;
use crate::presenca::{Ativo, Chamada as Microfone, Presenca, Voz};
use crate::{dados, site};

/// O mesmo tempo que o convite fica na tela de quem foi chamado.
const CONVITE: Duration = Duration::from_secs(30);
/// Mais que isto, a página morreu no caminho.
const PARA_ENTRAR: Duration = Duration::from_secs(40);
const VOLUME: u8 = 80;

/// O que clicaram no jogo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "faz", rename_all = "snake_case")]
pub enum Ordem {
    Entrar,
    Sair,
    Microfone { ligado: bool },
    Som { ligado: bool },
    Volume { volume: u8 },
    /// Só para quem pediu: a outra pessoa não fica sabendo.
    Calar { nick: String, sim: bool },
    Chamar { nick: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Desejo {
    dentro: bool,
    mudo: bool,
    som: bool,
    volume: u8,
    calados: Vec<String>,
}

impl Default for Desejo {
    fn default() -> Self {
        Self { dentro: false, mudo: true, som: true, volume: VOLUME, calados: Vec::new() }
    }
}

impl Desejo {
    fn cumprir(&mut self, ordem: Ordem) {
        match ordem {
            Ordem::Microfone { ligado } => self.mudo = !ligado,
            Ordem::Som { ligado } => {
                self.som = ligado;
                if ligado && self.volume == 0 {
                    self.volume = VOLUME;
                }
            }
            Ordem::Volume { volume } => {
                self.volume = volume.min(100);
                self.som = volume > 0;
            }
            Ordem::Calar { nick, sim } => {
                self.calados.retain(|c| *c != nick);
                if sim {
                    self.calados.push(nick);
                }
            }
            Ordem::Entrar | Ordem::Sair | Ordem::Chamar { .. } => {}
        }
    }
}

/// Como está a sala de voz, contado pela página a cada mudança. O primeiro da lista é o próprio jogador.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Relato {
    mudo: bool,
    falando: Vec<String>,
    pessoas: Vec<NaSala>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct NaSala {
    nick: String,
    mudo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Passo {
    Fora,
    Entrando,
    Dentro,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Rosto {
    nick: String,
    visual: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Pessoa {
    #[serde(flatten)]
    rosto: Rosto,
    mudo: bool,
    calado: bool,
}

/// Tudo o que o painel do jogo desenha, menos quem fala, que muda muito mais.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Vista {
    passo: Passo,
    mudo: bool,
    som: bool,
    volume: u8,
    pessoas: Vec<Pessoa>,
    chamando: Vec<Rosto>,
    livres: Vec<Rosto>,
}

#[derive(Default)]
struct Guardado {
    /// O site tem voz: sem isto o jogo não mostra o telefone.
    tem: bool,
    desejo: Desejo,
    relato: Option<Relato>,
    chamando: Vec<(String, Instant)>,
    enviado: Option<Vista>,
    falam: Vec<String>,
    /// Muda a cada entrada: o prazo de uma não derruba a seguinte.
    vez: u64,
}

impl Guardado {
    fn vista(&self, eu: Option<&str>, lista: &[Ativo]) -> Vista {
        let rosto = |nick: &str| Rosto { nick: nick.to_owned(), visual: lista.iter().find(|a| a.nick == nick).and_then(|a| a.visual.clone()) };
        let pessoa = |nick: &str, mudo| Pessoa { rosto: rosto(nick), mudo, calado: self.desejo.calados.iter().any(|c| c == nick) };
        let relato = self.relato.as_ref().filter(|_| self.desejo.dentro);
        let outros = || lista.iter().filter(|a| Some(a.nick.as_str()) != eu);
        let pessoas: Vec<_> = match relato {
            Some(r) => r.pessoas.iter().map(|p| pessoa(&p.nick, p.mudo)).collect(),
            None => outros().filter_map(|a| Some(pessoa(&a.nick, a.chamada? == Microfone::Muda))).collect(),
        };
        let chama = |nick: &str| self.chamando.iter().any(|(c, _)| c == nick);
        let livre = |a: &&Ativo| a.chamada.is_none() && !chama(&a.nick) && !pessoas.iter().any(|p| p.rosto.nick == a.nick);
        Vista {
            passo: match (self.desejo.dentro, relato) {
                (false, _) => Passo::Fora,
                (true, None) => Passo::Entrando,
                (true, Some(_)) => Passo::Dentro,
            },
            mudo: relato.is_none_or(|r| r.mudo),
            som: self.desejo.som,
            volume: self.desejo.volume,
            chamando: self.chamando.iter().map(|(nick, _)| rosto(nick)).collect(),
            livres: outros().filter(livre).map(|a| rosto(&a.nick)).collect(),
            pessoas,
        }
    }

    /// Diz quem acabou de entrar. `None` também quando a pessoa já tinha saído e isto chegou atrasado.
    fn anotar(&mut self, relato: Relato) -> Option<String> {
        if !self.desejo.dentro {
            return None;
        }
        self.chamando.retain(|(nick, _)| !relato.pessoas.iter().any(|p| p.nick == *nick));
        let antes = self.relato.replace(relato);
        let agora = self.relato.as_ref()?;
        antes.and_then(|antes| agora.pessoas.iter().rev().find(|p| !antes.pessoas.iter().any(|a| a.nick == p.nick)).map(|p| p.nick.clone()))
    }

    fn largar(&mut self) {
        self.desejo.dentro = false;
        self.desejo.mudo = true;
        self.relato = None;
        self.chamando.clear();
    }
}

pub struct Chamada(Mutex<Guardado>);

impl Default for Chamada {
    fn default() -> Self {
        let volume = dados::ler().volume_da_chamada.min(100);
        Self(Mutex::new(Guardado { desejo: Desejo { volume, som: volume > 0, ..Desejo::default() }, ..Guardado::default() }))
    }
}

impl Chamada {
    /// Quem tem esta tranca pode pedir a da presença; o contrário, nunca.
    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn recado(app: &AppHandle, texto: &str) {
        app.state::<Canal>().responder(&Resposta::Recado { texto });
    }

    /// Conta à página o que a pessoa quer e ao jogo como está.
    fn avisar(app: &AppHandle) {
        let desejo = app.state::<Self>().abrir().desejo.clone();
        #[cfg(target_os = "macos")]
        crate::pagina::acordar(app, desejo.dentro);
        let _ = app.emit("chamada", desejo);
        Self::enviar(app);
    }

    /// Só escreve ao jogo o que mudou.
    pub fn enviar(app: &AppHandle) {
        let (eu, canal, presenca) = (app.state::<Self>(), app.state::<Canal>(), app.state::<Presenca>());
        let sem_ela = app.state::<Moderacao>().tirou(Parte::Chamada);
        let mut g = eu.abrir();
        if sem_ela || (!g.tem && !g.desejo.dentro) {
            if g.enviado.take().is_some() {
                canal.responder(&Resposta::SemChamada);
            }
            return;
        }
        let vista = presenca.com_a_lista(|eu, lista| g.vista(eu, lista));
        if g.enviado.as_ref() != Some(&vista) {
            canal.responder(&Resposta::Chamada(&vista));
            g.enviado = Some(vista);
        }
        let falam = g.relato.as_ref().map(|r| r.falando.clone()).unwrap_or_default();
        if g.falam != falam {
            canal.responder(&Resposta::Falando { nicks: &falam });
            g.falam = falam;
        }
    }

    pub fn atender(app: &AppHandle, ordem: Ordem) {
        match ordem {
            Ordem::Entrar => {
                Self::entrar(app);
            }
            Ordem::Sair => Self::sair(app),
            Ordem::Chamar { nick } => {
                let app = app.clone();
                std::thread::spawn(move || Self::chamar(&app, &nick));
            }
            outra => {
                app.state::<Self>().abrir().desejo.cumprir(outra);
                Self::avisar(app);
            }
        }
    }

    /// `false`: falta confirmar o habbo no launcher ou ser liberado.
    fn entrar(app: &AppHandle) -> bool {
        if app.state::<Moderacao>().tirou(Parte::Chamada) {
            return false;
        }
        if let Err(falta) = Presenca::passe(app) {
            Self::recado(app, falta);
            return false;
        }
        let mut g = app.state::<Self>().inner().abrir();
        if g.desejo.dentro {
            return true;
        }
        g.largar();
        g.desejo.dentro = true;
        g.vez += 1;
        let vez = g.vez;
        drop(g);
        Self::avisar(app);
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(PARA_ENTRAR);
            let g = app.state::<Self>().inner().abrir();
            let parou = g.vez == vez && g.desejo.dentro && g.relato.is_none();
            drop(g);
            if parou {
                Self::caiu(&app, Some("A chamada não abriu"));
            }
        });
        true
    }

    pub fn sair(app: &AppHandle) {
        let mut g = app.state::<Self>().inner().abrir();
        g.largar();
        let volume = g.desejo.volume;
        drop(g);
        Self::avisar(app);
        Presenca::na_voz(app, None);
        let lembrado = dados::ler();
        if lembrado.volume_da_chamada != volume {
            let _ = dados::guardar(&dados::Lembrado { volume_da_chamada: volume, ..lembrado });
        }
    }

    /// A página não conseguiu entrar, a sala caiu ou a própria página recomeçou.
    pub fn caiu(app: &AppHandle, porque: Option<&str>) {
        Self::sair(app);
        if let Some(porque) = porque {
            Self::recado(app, porque);
        }
    }

    /// `problema` vem quando o microfone não obedeceu: o desejo volta a ser o que está valendo.
    pub fn contar(app: &AppHandle, relato: Relato, problema: Option<&str>) {
        let mut g = app.state::<Self>().inner().abrir();
        let (mudo, falando) = (relato.mudo, relato.falando.clone());
        if problema.is_some() {
            g.desejo.mudo = mudo;
        }
        let entrou = g.anotar(relato);
        let dentro = g.desejo.dentro;
        drop(g);
        if !dentro {
            return;
        }
        Self::enviar(app);
        Presenca::na_voz(app, Some(Voz { mudo, falando }));
        if let Some(texto) = problema.map(str::to_owned).or(entrou.map(|nick| format!("{nick} entrou"))) {
            Self::recado(app, &texto);
        }
    }

    /// Quem chama entra primeiro. O convite só aparece como feito depois que o site aceitar.
    fn chamar(app: &AppHandle, nick: &str) {
        if !Self::entrar(app) {
            return;
        }
        let Ok(passe) = Presenca::passe(app) else { return };
        if let Err(porque) = site::chamar(&passe, nick) {
            return Self::recado(app, &porque);
        }
        let mut g = app.state::<Self>().inner().abrir();
        if !g.desejo.dentro {
            return;
        }
        g.chamando.retain(|(c, _)| c != nick);
        g.chamando.push((nick.to_owned(), Instant::now() + CONVITE));
        drop(g);
        Self::enviar(app);
        Self::recado(app, &format!("Chamando {nick}"));
        std::thread::sleep(CONVITE);
        app.state::<Self>().abrir().chamando.retain(|(_, ate)| *ate > Instant::now());
        Self::enviar(app);
    }

    pub fn convidar(app: &AppHandle, nick: &str, visual: Option<&str>) {
        if !app.state::<Moderacao>().tirou(Parte::Chamada) && !app.state::<Self>().abrir().desejo.dentro {
            app.state::<Canal>().responder(&Resposta::Convite { nick, visual });
        }
    }

    /// O jogo se ligou: conta tudo de novo, com o telefone só se o site tiver voz.
    pub fn no_jogo(app: &AppHandle) {
        let mut g = app.state::<Self>().inner().abrir();
        g.enviado = None;
        g.falam.clear();
        drop(g);
        Self::conferir(app);
    }

    /// O site pode ter ligado ou desligado a voz desde a última vez.
    pub fn conferir(app: &AppHandle) {
        let app = app.clone();
        std::thread::spawn(move || {
            let tem = site::tem_voz();
            app.state::<Self>().abrir().tem = tem;
            Self::enviar(&app);
        });
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ativo(nick: &str, chamada: Option<Microfone>) -> Ativo {
        Ativo { nick: nick.into(), visual: Some(format!("hd-{nick}")), musica: false, chamada }
    }

    fn relato(pessoas: &[(&str, bool)]) -> Relato {
        Relato { mudo: true, falando: vec![], pessoas: pessoas.iter().map(|(nick, mudo)| NaSala { nick: (*nick).into(), mudo: *mudo }).collect() }
    }

    fn nicks(rostos: &[Rosto]) -> Vec<&str> {
        rostos.iter().map(|r| r.nick.as_str()).collect()
    }

    fn com_gente() -> Vec<Ativo> {
        vec![ativo("Eu", None), ativo("Lia", Some(Microfone::Muda)), ativo("Nico", Some(Microfone::Aberta)), ativo("Tom", None)]
    }

    #[test]
    fn de_fora_ve_quem_esta_na_chamada_e_quem_da_para_chamar() {
        let v = Guardado::default().vista(Some("Eu"), &com_gente());
        assert_eq!((v.passo, v.mudo), (Passo::Fora, true));
        assert_eq!(v.pessoas.iter().map(|p| (p.rosto.nick.as_str(), p.mudo)).collect::<Vec<_>>(), [("Lia", true), ("Nico", false)]);
        assert_eq!(nicks(&v.livres), ["Tom"]);
    }

    #[test]
    fn de_dentro_vale_a_sala_de_voz_e_nao_o_site() {
        let mut g = Guardado::default();
        g.desejo.dentro = true;
        assert_eq!(g.vista(Some("Eu"), &com_gente()).passo, Passo::Entrando);
        g.desejo.cumprir(Ordem::Calar { nick: "Escondida".into(), sim: true });
        g.chamando.push(("Tom".into(), Instant::now()));
        // O site ainda não sabe que a Escondida entrou nem que o Nico já saiu.
        assert_eq!(g.anotar(relato(&[("Eu", true), ("Escondida", false)])), None);
        let v = g.vista(Some("Eu"), &com_gente());
        assert_eq!(v.passo, Passo::Dentro);
        assert_eq!(v.pessoas.iter().map(|p| (p.rosto.nick.as_str(), p.calado)).collect::<Vec<_>>(), [("Eu", false), ("Escondida", true)]);
        assert_eq!((v.pessoas[0].rosto.visual.as_deref(), &v.pessoas[1].rosto.visual), (Some("hd-Eu"), &None));
        assert_eq!((nicks(&v.chamando), nicks(&v.livres)), (vec!["Tom"], vec![]));
    }

    #[test]
    fn quem_entra_e_anunciado_e_deixa_de_estar_sendo_chamado() {
        let mut g = Guardado::default();
        g.desejo.dentro = true;
        g.chamando.push(("Tom".into(), Instant::now()));
        assert_eq!(g.anotar(relato(&[("Eu", true)])), None);
        assert_eq!(g.anotar(relato(&[("Eu", true), ("Tom", true)])).as_deref(), Some("Tom"));
        assert!(g.chamando.is_empty());
        g.largar();
        assert_eq!(g.anotar(relato(&[("Eu", false), ("Lia", true)])), None);
        assert!(g.relato.is_none() && g.desejo.mudo, "um aviso atrasado não traz a pessoa de volta");
    }

    #[test]
    fn o_som_volta_mesmo_depois_do_volume_no_zero() {
        let mut d = Desejo::default();
        d.cumprir(Ordem::Volume { volume: 0 });
        assert_eq!((d.som, d.volume), (false, 0));
        d.cumprir(Ordem::Som { ligado: true });
        assert_eq!((d.som, d.volume), (true, VOLUME));
        d.cumprir(Ordem::Volume { volume: 250 });
        assert_eq!(d.volume, 100);
    }

    #[test]
    fn fala_a_lingua_do_jogo_e_a_da_pagina() {
        let mut g = Guardado::default();
        g.desejo.dentro = true;
        g.anotar(relato(&[("Lua", false)]));
        assert_eq!(
            serde_json::to_string(&g.vista(None, &[])).expect("json"),
            r#"{"passo":"dentro","mudo":true,"som":true,"volume":80,"pessoas":[{"nick":"Lua","visual":null,"mudo":false,"calado":false}],"chamando":[],"livres":[]}"#
        );
        assert_eq!(serde_json::to_string(&g.desejo).expect("json"), r#"{"dentro":true,"mudo":true,"som":true,"volume":80,"calados":[]}"#);
        let lido: Relato = serde_json::from_str(r#"{"mudo":true,"falando":[],"pessoas":[{"nick":"Lua","mudo":false}]}"#).expect("lê");
        assert_eq!(lido, relato(&[("Lua", false)]));
    }
}
