//! O que a equipe decidiu sobre quem usa este launcher: um aviso, um tempo sem a chamada ou sem a música, ou o ban. Quem decide,
//! e quem escreve os textos, é o site; aqui a parte tirada fecha na hora, e o ban fecha o jogo.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::canal::Canal;
use crate::chamada::Chamada;
use crate::conta::{Acesso, Conta};
use crate::jogo::Jogo;
use crate::pedidos::Resposta;
use crate::presenca::Presenca;
use crate::tocador::Tocador;
use crate::{dados, site};

/// O tempo para ler antes de o jogo fechar. Quem conta é o jogo.
const PARA_LER: u32 = 20;
/// Passou disto e ele continua aberto: quem fecha é o launcher.
const PARA_FECHAR: Duration = Duration::from_secs(PARA_LER as u64 + 5);
/// Ainda sem resposta do site: nenhuma regra dele é igual a esta.
const SEM_REGRA: &str = "-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Aviso,
    Chamada,
    Musica,
    Tudo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Chamada,
    Musica,
}

/// Uma decisão, com os textos já prontos para a pessoa ler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Medida {
    id: u32,
    tipo: Tipo,
    titulo: String,
    volta: String,
    curta: String,
    motivo: String,
    recado: Option<String>,
    #[serde(default)]
    nota: String,
    /// Quando acaba, como o site escreve. Só a tela usa.
    ate: Option<String>,
    lido: bool,
}

/// O que o site responde sobre o acesso deste habbo.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ficha {
    liberado: bool,
    atualizar: bool,
    regra: Option<String>,
    limite: Option<Medida>,
    aviso: Option<Medida>,
}

/// A mesma decisão, como a janela do jogo a recebe.
#[derive(Debug, PartialEq, Serialize)]
pub struct NoJogo<'a> {
    id: u32,
    titulo: &'a str,
    volta: &'a str,
    motivo: &'a str,
    recado: Option<&'a str>,
    nota: &'a str,
    fecha_em: Option<u32>,
}

/// O que a tela do launcher mostra.
#[derive(Serialize)]
pub struct Situacao {
    acesso: Acesso,
    limite: Option<Medida>,
    aviso: Option<Medida>,
}

impl Ficha {
    pub fn acesso(&self) -> Acesso {
        match &self.limite {
            _ if self.liberado => Acesso::Liberado,
            Some(l) if l.tipo == Tipo::Tudo => Acesso::Banido,
            _ if self.atualizar => Acesso::Atualizar,
            _ => Acesso::Esperando,
        }
    }

    fn banido(&self) -> Option<u32> {
        self.limite.as_ref().filter(|l| l.tipo == Tipo::Tudo).map(|l| l.id)
    }

    /// O texto curto de quem está sem esta parte.
    fn sem(&self, parte: Parte) -> Option<&str> {
        let tipo = if parte == Parte::Chamada { Tipo::Chamada } else { Tipo::Musica };
        self.limite.as_ref().filter(|l| l.tipo == tipo).map(|l| l.curta.as_str())
    }

    /// Qual janela o jogo mostra: o ban sempre, o resto só até a pessoa ler.
    fn para_ler(&self) -> Option<&Medida> {
        let novo = |m: &&Medida| m.tipo == Tipo::Tudo || !m.lido;
        self.limite.as_ref().filter(novo).or(self.aviso.as_ref().filter(novo))
    }

    /// Como no site: ler esta é ler também as de antes dela. Diz se mudou alguma coisa.
    fn ler(&mut self, id: u32) -> bool {
        let antes = self.clone();
        self.aviso.take_if(|a| a.id <= id);
        if let Some(l) = self.limite.as_mut().filter(|l| l.id <= id) {
            l.lido = true;
        }
        *self != antes
    }
}

impl Medida {
    fn no_jogo(&self) -> NoJogo<'_> {
        NoJogo {
            id: self.id,
            titulo: &self.titulo,
            volta: &self.volta,
            motivo: &self.motivo,
            recado: self.recado.as_deref(),
            nota: &self.nota,
            fecha_em: (self.tipo == Tipo::Tudo).then_some(PARA_LER),
        }
    }
}

#[derive(Default)]
struct Guardado {
    ficha: Ficha,
    /// A janela que o jogo está mostrando.
    mostrada: Option<u32>,
    /// O ban que já está com o relógio correndo.
    fechando: Option<u32>,
}

#[derive(Default)]
pub struct Moderacao {
    guardado: Mutex<Guardado>,
    /// Uma pergunta ao site por vez: a resposta mais nova é sempre a que fica.
    pergunta: Mutex<()>,
}

impl Moderacao {
    /// Quem tem esta tranca só escreve ao jogo: não pede a da chamada nem a da presença.
    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.guardado.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn regra(&self) -> String {
        self.abrir().ficha.regra.clone().unwrap_or_else(|| SEM_REGRA.into())
    }

    pub fn tirou(&self, parte: Parte) -> bool {
        self.abrir().ficha.sem(parte).is_some()
    }

    pub fn situacao(&self, acesso: Acesso) -> Situacao {
        let g = self.abrir();
        Situacao { acesso, limite: g.ficha.limite.clone(), aviso: g.ficha.aviso.clone() }
    }

    /// Pergunta ao site o que este habbo pode e põe a resposta para valer.
    pub fn conferir(app: &AppHandle) -> Acesso {
        let (eu, conta) = (app.state::<Self>(), app.state::<Conta>());
        let _uma_por_vez = eu.pergunta.lock().unwrap_or_else(|e| e.into_inner());
        let nick = dados::ler().nick;
        let antes = conta.liberado(nick.as_deref());
        let (acesso, ficha) = conta.acesso(nick.as_deref());
        match ficha {
            Some(ficha) => Self::receber(app, ficha),
            // Trocou de habbo ou a sessão acabou: o que valia para o outro não vale mais.
            None if acesso == Acesso::SemProva => Self::receber(app, Ficha::default()),
            None => {}
        }
        // Liberaram agora: o neon e a chamada passam a valer sem fechar nada.
        if acesso == Acesso::Liberado && !antes {
            Presenca::recomecar(app);
        }
        acesso
    }

    /// O site avisou que a regra mudou. `false`: não deu para saber qual é a nova.
    pub fn conhece(app: &AppHandle, nova: &str) -> bool {
        Self::conferir(app);
        app.state::<Self>().regra() == nova
    }

    fn receber(app: &AppHandle, ficha: Ficha) {
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        if g.ficha == ficha {
            return;
        }
        g.ficha = ficha;
        let (banido, sem_chamada, sem_musica) = (g.ficha.banido().is_some(), g.ficha.sem(Parte::Chamada).is_some(), g.ficha.sem(Parte::Musica).is_some());
        drop(g);
        if banido || sem_musica {
            app.state::<Tocador>().fechar();
        }
        if banido || sem_chamada {
            Chamada::sair(app);
        }
        if banido {
            app.state::<Jogo>().cancelar(app);
        }
        Self::enviar(app);
        // O telefone some, ou volta, conforme o limite.
        Chamada::enviar(app);
        let _ = app.emit("acesso", ());
    }

    /// Conta ao jogo o que está travado e o que a pessoa ainda precisa ler.
    fn enviar(app: &AppHandle) {
        let (eu, canal) = (app.state::<Self>(), app.state::<Canal>());
        let mut g = eu.abrir();
        canal.responder(&Resposta::Travas { chamada: g.ficha.sem(Parte::Chamada), musica: g.ficha.sem(Parte::Musica) });
        let janela = g.ficha.para_ler();
        let id = janela.map(|m| m.id);
        if id != g.mostrada {
            match janela {
                Some(m) => canal.responder(&Resposta::Medida(m.no_jogo())),
                None => canal.responder(&Resposta::SemMedida),
            }
            g.mostrada = id;
        }
        let banido = g.ficha.banido().filter(|id| g.fechando != Some(*id));
        if banido.is_some() {
            g.fechando = banido;
        }
        drop(g);
        if let Some(id) = banido {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(PARA_FECHAR);
                let mut g = app.state::<Self>().inner().abrir();
                g.fechando = None;
                let ainda = g.ficha.banido() == Some(id);
                drop(g);
                if ainda {
                    app.state::<Jogo>().encerrar();
                }
            });
        }
    }

    /// O jogo se ligou e ainda não sabe de nada.
    pub fn no_jogo(app: &AppHandle) {
        app.state::<Self>().abrir().mostrada = None;
        Self::enviar(app);
    }

    pub fn leu(app: &AppHandle, id: u32) {
        if !app.state::<Self>().abrir().ficha.ler(id) {
            return;
        }
        Self::enviar(app);
        let _ = app.emit("acesso", ());
        let app = app.clone();
        std::thread::spawn(move || Presenca::quem(&app).map(|passe| site::leu(&passe, id)));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn medida(id: u32, tipo: Tipo) -> Medida {
        Medida {
            id,
            tipo,
            titulo: "Título".into(),
            volta: "Volta amanhã.".into(),
            curta: "Volta 29/12, 22:05".into(),
            motivo: "Ofensa".into(),
            recado: None,
            nota: String::new(),
            ate: None,
            lido: false,
        }
    }

    fn com(liberado: bool, limite: Option<Tipo>, aviso: bool) -> Ficha {
        Ficha { liberado, limite: limite.map(|t| medida(7, t)), aviso: aviso.then(|| medida(5, Tipo::Aviso)), ..Ficha::default() }
    }

    #[test]
    fn le_a_resposta_do_site_e_a_de_um_site_antigo() {
        let texto = r#"{"liberado":false,"regra":"7.0","limite":{"id":7,"tipo":"tudo","ate":"2026-12-30T01:05:00.000Z","motivo":"Ofensa","recado":"Chega","lido":false,
            "titulo":"Seu acesso está parado","volta":"Volta sozinho.","curta":"Volta 29/12, 22:05","nota":"Vale só aqui."}}"#;
        let ficha: Ficha = serde_json::from_str(texto).expect("lê");
        assert_eq!((ficha.acesso(), ficha.banido()), (Acesso::Banido, Some(7)));
        assert_eq!(serde_json::from_str::<Ficha>(r#"{"liberado":true}"#).expect("lê").acesso(), Acesso::Liberado);
    }

    #[test]
    fn cada_situacao_tem_o_seu_acesso() {
        let ver = |f: Ficha| f.acesso();
        assert_eq!(ver(com(true, Some(Tipo::Chamada), true)), Acesso::Liberado);
        assert_eq!(ver(com(false, None, false)), Acesso::Esperando);
        assert_eq!(ver(Ficha { atualizar: true, ..com(false, Some(Tipo::Musica), false) }), Acesso::Atualizar);
        assert_eq!(ver(Ficha { atualizar: true, ..com(false, Some(Tipo::Tudo), false) }), Acesso::Banido);
    }

    #[test]
    fn so_perde_a_parte_que_foi_tirada() {
        let sem = |tipo| {
            let f = com(true, Some(tipo), false);
            (f.sem(Parte::Chamada).is_some(), f.sem(Parte::Musica).is_some())
        };
        assert_eq!([sem(Tipo::Chamada), sem(Tipo::Musica)], [(true, false), (false, true)]);
    }

    #[test]
    fn o_limite_vem_antes_do_aviso_e_o_lido_nao_volta() {
        let mut f = com(true, Some(Tipo::Chamada), true);
        assert_eq!(f.para_ler().map(|m| m.id), Some(7));
        assert!(f.ler(5));
        assert_eq!((f.aviso.is_none(), f.para_ler().map(|m| m.id)), (true, Some(7)));
        assert!(f.ler(7) && !f.ler(7));
        assert_eq!((f.para_ler(), f.sem(Parte::Chamada)), (None, Some("Volta 29/12, 22:05")));
    }

    #[test]
    fn o_ban_conta_os_segundos_e_nao_some_por_ter_sido_lido() {
        let mut f = com(false, Some(Tipo::Tudo), false);
        f.ler(7);
        assert_eq!(f.para_ler().map(|m| m.no_jogo().fecha_em), Some(Some(20)));
        assert_eq!(medida(5, Tipo::Aviso).no_jogo().fecha_em, None);
    }
}
