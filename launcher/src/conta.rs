//! A prova de que o habbo é da pessoa: ela cola um código do site na missão, uma vez só. Sem senha, e nada a ver com o código de login do Habbo.
//! Provar não basta: o dono do site ainda libera cada habbo. A trava de verdade está no site; aqui ela só fecha o Jogar.
//! O bilhete da sessão fica neste computador, num arquivo que só este usuário lê, e só vai para o nosso site.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::moderacao::Ficha;
use crate::site::Falha;
use crate::{dados, site};

/// Com o site fora do ar, a última liberação ainda abre o jogo por este tempo.
const SEM_O_SITE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const REGRAVAR: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Sessao {
    nick: String,
    bilhete: String,
    /// Quando o site disse pela última vez que este habbo pode usar o launcher, em segundos.
    #[serde(default)]
    liberado_em: Option<u64>,
}

/// O que a tela mostra no lugar do Jogar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Acesso {
    SemProva,
    Esperando,
    /// O site não respondeu, e não há uma liberação recente guardada.
    SemSite,
    /// A equipe tirou o acesso, por um tempo ou para sempre.
    Banido,
    /// O site só aceita um launcher mais novo.
    Atualizar,
    Liberado,
}

fn agora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Default)]
struct Guardada {
    sessao: Option<Sessao>,
    /// O código que está esperando na missão, preso a este bilhete.
    pedido: Option<(String, String)>,
}

pub struct Conta(Mutex<Guardada>);

/// O que a tela diz depois de conferir a missão.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum Conferida {
    Certo,
    NaoAchou { missao: String },
    Cedo { espera: u64 },
    Venceu,
}

fn arquivo() -> std::path::PathBuf {
    dados::pasta().join("conta.json")
}

fn mesmo(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn guardar(onde: &Path, sessao: &Sessao) -> Result<(), String> {
    dados::gravar_so_meu(onde, &serde_json::to_vec(sessao).map_err(|e| e.to_string())?)
}

impl Default for Conta {
    fn default() -> Self {
        let sessao = std::fs::read(arquivo()).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Self(Mutex::new(Guardada { sessao, pedido: None }))
    }
}

impl Conta {
    fn abrir(&self) -> MutexGuard<'_, Guardada> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// O bilhete, se a prova é deste nick. Trocou de habbo no launcher: a prova do outro não serve, mas continua guardada.
    pub fn bilhete(&self, nick: Option<&str>) -> Option<String> {
        self.abrir().sessao.as_ref().filter(|s| nick.is_some_and(|n| mesmo(n, &s.nick))).map(|s| s.bilhete.clone())
    }

    pub fn pedir(&self, nick: &str) -> Result<String, String> {
        let (codigo, bilhete) = site::pedir_codigo(nick)?;
        self.abrir().pedido = Some((nick.to_owned(), bilhete));
        Ok(codigo)
    }

    pub fn conferir(&self) -> Result<Conferida, String> {
        let Some((nick, bilhete)) = self.abrir().pedido.clone() else { return Ok(Conferida::Venceu) };
        let resposta = site::conferir_missao(&bilhete)?;
        let feito = match resposta {
            site::Missao::Achou { sessao } => {
                let sessao = Sessao { nick, bilhete: sessao, liberado_em: None };
                guardar(&arquivo(), &sessao)?;
                *self.abrir() = Guardada { sessao: Some(sessao), pedido: None };
                return Ok(Conferida::Certo);
            }
            site::Missao::NaoAchou { missao } => Conferida::NaoAchou { missao },
            site::Missao::Cedo { espera } => Conferida::Cedo { espera },
            site::Missao::Venceu => Conferida::Venceu,
        };
        if feito == Conferida::Venceu {
            self.abrir().pedido = None;
        }
        Ok(feito)
    }

    /// O que se sabe sem perguntar ao site.
    pub fn liberado(&self, nick: Option<&str>) -> bool {
        let g = self.abrir();
        let em = g.sessao.as_ref().filter(|s| nick.is_some_and(|n| mesmo(n, &s.nick))).and_then(|s| s.liberado_em);
        em.is_some_and(|em| agora().saturating_sub(em) < SEM_O_SITE.as_secs())
    }

    /// Pergunta ao site e guarda a resposta. Sem a ficha, o site não respondeu ou não há de quem perguntar.
    pub fn acesso(&self, nick: Option<&str>) -> (Acesso, Option<Ficha>) {
        let Some(bilhete) = self.bilhete(nick) else { return (Acesso::SemProva, None) };
        let resposta = site::acesso(&bilhete);
        let acesso = self.anotar(nick, &bilhete, resposta.as_ref());
        (acesso, resposta.ok())
    }

    fn anotar(&self, nick: Option<&str>, bilhete: &str, resposta: Result<&Ficha, &Falha>) -> Acesso {
        match resposta {
            Ok(ficha) => {
                let acesso = ficha.acesso();
                self.liberar(bilhete, acesso == Acesso::Liberado);
                acesso
            }
            Err(Falha::SemAcesso) => {
                self.liberar(bilhete, false);
                Acesso::Esperando
            }
            Err(Falha::SemConta) => {
                self.esquecer(bilhete);
                Acesso::SemProva
            }
            Err(Falha::Outra) if self.liberado(nick) => Acesso::Liberado,
            Err(Falha::Outra) => Acesso::SemSite,
        }
    }

    pub fn liberar(&self, bilhete: &str, sim: bool) {
        let mut g = self.abrir();
        if let Some(s) = g.sessao.as_mut().filter(|s| s.bilhete == bilhete) {
            // A mesma resposta de há pouco não vale uma gravação.
            let recente = s.liberado_em.is_some_and(|em| agora().saturating_sub(em) < REGRAVAR.as_secs());
            if sim == s.liberado_em.is_some() && (recente || !sim) {
                return;
            }
            s.liberado_em = sim.then(agora);
            // Sem conseguir gravar, vale só até fechar o launcher.
            let _ = guardar(&arquivo(), s);
        }
    }

    /// O site não reconhece mais esta sessão.
    pub fn esquecer(&self, bilhete: &str) {
        let mut g = self.abrir();
        if g.sessao.take_if(|s| s.bilhete == bilhete).is_some() {
            let _ = std::fs::remove_file(arquivo());
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_prova_so_vale_para_o_nick_dela() {
        let conta = Conta(Mutex::new(Guardada { sessao: Some(Sessao { nick: ",Lua".into(), bilhete: "b".into(), liberado_em: None }), pedido: None }));
        assert_eq!(conta.bilhete(Some(",lua")).as_deref(), Some("b"));
        assert_eq!((conta.bilhete(Some("Sol")), conta.bilhete(None)), (None, None));
    }

    #[test]
    fn sem_o_site_a_liberacao_vale_so_por_alguns_dias_e_so_para_o_nick_dela() {
        let com = |ha: Option<u64>| {
            Conta(Mutex::new(Guardada { sessao: Some(Sessao { nick: "Lua".into(), bilhete: "b".into(), liberado_em: ha.map(|s| agora() - s) }), pedido: None }))
        };
        let dia = 24 * 60 * 60;
        let ve = |ha, nick| com(ha).anotar(Some(nick), "b", Err(&Falha::Outra));
        assert_eq!([ve(Some(6 * dia), "lua"), ve(Some(8 * dia), "Lua"), ve(None, "Lua")], [Acesso::Liberado, Acesso::SemSite, Acesso::SemSite]);
        assert!(!com(Some(0)).liberado(Some("Sol")) && !com(Some(0)).liberado(None));
    }

    #[test]
    fn a_prova_guardada_antes_da_liberacao_existir_ainda_serve() {
        let antiga: Sessao = serde_json::from_str(r#"{"nick":"Lua","bilhete":"b"}"#).expect("json");
        assert_eq!(antiga.liberado_em, None);
    }

    #[test]
    fn sem_pedido_nao_ha_o_que_conferir() {
        let conta = Conta(Mutex::new(Guardada::default()));
        assert_eq!(conta.conferir(), Ok(Conferida::Venceu));
    }

    #[cfg(unix)]
    #[test]
    fn so_este_usuario_le_a_prova() {
        use std::os::unix::fs::PermissionsExt;
        let onde = std::env::temp_dir().join(format!("habbostuff-conta-{}.json", std::process::id()));
        let sessao = Sessao { nick: "Lua".into(), bilhete: "b".into(), liberado_em: None };
        guardar(&onde, &sessao).expect("gravou");
        let modo = std::fs::metadata(&onde).expect("existe").permissions().mode() & 0o777;
        let lida: Sessao = serde_json::from_slice(&std::fs::read(&onde).expect("lê")).expect("json");
        std::fs::remove_file(&onde).expect("apagou");
        assert_eq!((modo, lida), (0o600, sessao));
    }
}
