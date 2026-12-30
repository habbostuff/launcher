//! Quem, entre os que usam o launcher, está ouvindo música ou em chamada, para o jogo pôr o neon sobre a cabeça.
//! Só funciona com o jogo aberto e com o habbo confirmado. O site sabe o que a pessoa faz, nunca em que quarto ela está.
//! Quem está falando não passa pelo site: a sala de voz conta direto a este launcher.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::canal::Canal;
use crate::conta::{Acesso, Conta};
use crate::moderacao::Moderacao;
use crate::pedidos::Resposta;
use crate::site::{self, Falha, Passe};
use crate::tocador::Tocador;
use crate::{chamada, dados};

const ESPERA: Duration = Duration::from_secs(2);
const MAIOR_ESPERA: Duration = Duration::from_secs(60);
/// Um tropeço da rede não apaga os neons; mais que isto, a lista já não vale.
const TROPECOS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chamada {
    Aberta,
    Muda,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Ativo {
    pub nick: String,
    #[serde(default)]
    pub visual: Option<String>,
    pub musica: bool,
    pub chamada: Option<Chamada>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Contado {
    pub mostrar: bool,
    pub musica: bool,
    pub chamada: Option<Chamada>,
}

/// A sala de voz deste launcher, contada a cada mudança.
#[derive(Debug, Clone, PartialEq)]
pub struct Voz {
    pub mudo: bool,
    pub falando: Vec<String>,
}

/// O neon de uma pessoa, com o nome que o jogo entende.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Neon {
    nick: String,
    faz: &'static str,
}

#[derive(Default)]
struct Guardado {
    /// Com que nick esta pessoa aparece para os outros.
    eu: Option<String>,
    no_jogo: bool,
    /// O habbo com que ela está jogando: a mesma conta do Habbo tem vários. `None` até ela entrar no hotel.
    avatar: Option<String>,
    musica: bool,
    voz: Option<Voz>,
    lista: Vec<Ativo>,
    enviado: Option<Vec<Neon>>,
    /// Quem a equipe tirou da tela de todos. Sem o site, vale o que ele disse por último.
    sumidos: Vec<String>,
    sumidos_enviados: bool,
    /// Muda quando a leitura recomeça: a antiga percebe e termina.
    vez: u64,
    /// O último convite já entregue ao jogo.
    convite: u64,
}

#[derive(Default)]
pub struct Presenca {
    guardado: Mutex<Guardado>,
    /// Um aviso ao site por vez, sempre com o estado de agora: o último a chegar é o mais novo.
    aviso: Mutex<()>,
}

impl Guardado {
    /// Dentro do hotel, todo mundo que usa o launcher aparece.
    fn contado(&self) -> Contado {
        let chamada = self.voz.as_ref().map(|v| if v.mudo { Chamada::Muda } else { Chamada::Aberta });
        Contado { mostrar: self.no_jogo && self.avatar.is_some(), musica: self.musica, chamada }
    }

    fn neons(&self) -> Vec<Neon> {
        let falando = |nick: &String| self.voz.as_ref().is_some_and(|v| v.falando.contains(nick));
        self.lista
            .iter()
            .map(|a| {
                let faz = match (a.musica, a.chamada) {
                    (false, None) => "launcher",
                    (true, None) => "musica",
                    (false, Some(Chamada::Muda)) => "mudo",
                    (true, Some(Chamada::Muda)) => "musica-mudo",
                    (false, Some(Chamada::Aberta)) if falando(&a.nick) => "falando",
                    (true, Some(Chamada::Aberta)) if falando(&a.nick) => "musica-falando",
                    (false, Some(Chamada::Aberta)) => "chamada",
                    (true, Some(Chamada::Aberta)) => "musica-chamada",
                };
                Neon { nick: a.nick.clone(), faz }
            })
            .collect()
    }
}

impl Presenca {
    /// A sessão do habbo confirmado, se houver.
    pub fn bilhete(app: &AppHandle) -> Option<String> {
        app.state::<Conta>().bilhete(dados::ler().nick.as_deref())
    }

    /// A conta confirmada, com o avatar que está no jogo.
    pub fn quem(app: &AppHandle) -> Option<Passe> {
        Some(Passe { bilhete: Self::bilhete(app)?, avatar: app.state::<Self>().abrir().avatar.clone() })
    }

    /// O mesmo, só para quem já pode usar música e chamada. Se não, o que falta, em poucas palavras.
    pub fn passe(app: &AppHandle) -> Result<Passe, &'static str> {
        let passe = Self::quem(app).ok_or("Confirme no launcher")?;
        if app.state::<Conta>().liberado(dados::ler().nick.as_deref()) { Ok(passe) } else { Err("Acesso não liberado") }
    }

    pub fn com_a_lista<T>(&self, ver: impl FnOnce(Option<&str>, &[Ativo]) -> T) -> T {
        let g = self.abrir();
        ver(g.eu.as_deref(), &g.lista)
    }

    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.guardado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// O jogo se ligou ou se foi. Ao sair, o site ainda precisa saber de que avatar se trata.
    pub fn no_jogo(app: &AppHandle, sim: bool) {
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        g.no_jogo = sim;
        if sim {
            g.avatar = None;
            g.sumidos_enviados = false;
        }
        drop(g);
        Self::recomecar(app);
    }

    /// O jogo repete isto a cada quarto: só a primeira vez, ou um avatar novo, muda alguma coisa.
    pub fn jogando(app: &AppHandle, nick: String) {
        let antes = {
            let eu = app.state::<Self>();
            let mut g = eu.abrir();
            if g.avatar.as_ref() == Some(&nick) {
                return;
            }
            g.avatar.replace(nick)
        };
        // O que estava ligado era no nome do outro.
        if antes.is_some() {
            Self::largar_tudo(app);
        }
        Self::recomecar(app);
    }

    /// Fecha a música e sai da chamada. O jogo continua aberto.
    pub fn largar_tudo(app: &AppHandle) {
        app.state::<Tocador>().fechar();
        chamada::Chamada::sair(app);
    }

    /// Confirmou o habbo, foi liberado ou trocou de habbo.
    pub fn recomecar(app: &AppHandle) {
        let nick = dados::ler().nick.filter(|_| Self::bilhete(app).is_some());
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        g.eu = nick.map(|nick| g.avatar.clone().unwrap_or(nick));
        g.vez += 1;
        g.lista.clear();
        g.enviado = None;
        let (vez, no_jogo) = (g.vez, g.no_jogo);
        drop(g);
        Self::enviar(app);
        let app = app.clone();
        std::thread::spawn(move || {
            Self::contar(&app);
            if no_jogo {
                Self::acompanhar(&app, vez);
            }
        });
    }

    pub fn tocando(app: &AppHandle, sim: bool) {
        let antes = std::mem::replace(&mut app.state::<Self>().abrir().musica, sim);
        if antes != sim {
            Self::avisar(app);
        }
    }

    pub fn na_voz(app: &AppHandle, voz: Option<Voz>) {
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        let antes = g.contado();
        g.voz = voz;
        let mudou = g.contado() != antes;
        drop(g);
        Self::enviar(app);
        if mudou {
            Self::avisar(app);
        }
    }

    fn avisar(app: &AppHandle) {
        let app = app.clone();
        std::thread::spawn(move || Self::contar(&app));
    }

    fn contar(app: &AppHandle) {
        let eu = app.state::<Self>();
        let _um_por_vez = eu.aviso.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(passe) = Self::quem(app) {
            let contado = eu.abrir().contado();
            let _ = site::contar_presenca(&passe, &contado);
        }
    }

    /// Só escreve ao jogo quando algum neon mudou.
    fn enviar(app: &AppHandle) {
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        let neons = g.neons();
        if g.enviado.as_ref() != Some(&neons) {
            app.state::<Canal>().responder(&Resposta::Neons { pessoas: &neons });
            g.enviado = Some(neons);
        }
        if !std::mem::replace(&mut g.sumidos_enviados, true) {
            app.state::<Canal>().responder(&Resposta::Sumidos { nicks: &g.sumidos });
        }
        drop(g);
        chamada::Chamada::enviar(app);
    }

    fn sumir(&self, nicks: Vec<String>) {
        let mut g = self.abrir();
        if g.sumidos != nicks {
            g.sumidos = nicks;
            g.sumidos_enviados = false;
        }
    }

    fn receber(app: &AppHandle, vez: u64, eu_sou: Option<String>, lista: Vec<Ativo>) {
        let eu = app.state::<Self>();
        let mut g = eu.abrir();
        if g.vez != vez {
            return;
        }
        g.lista = lista;
        g.eu = eu_sou.or(g.eu.take());
        drop(g);
        Self::enviar(app);
    }

    fn vale(app: &AppHandle, vez: u64) -> bool {
        app.state::<Self>().abrir().vez == vez
    }

    /// Cada pergunta fica no site até alguém mudar. Parado, é um pedido pequeno a cada 25 s.
    fn acompanhar(app: &AppHandle, vez: u64) {
        let Some(passe) = Self::quem(app) else { return };
        let (mut versao, mut tropecos) = (0, 0);
        while Self::vale(app, vez) {
            let (convite, regra) = (app.state::<Self>().abrir().convite, app.state::<Moderacao>().regra());
            match site::presenca(&passe, versao, convite, &regra) {
                Ok(l) => {
                    versao = l.versao;
                    // Sem conseguir saber o que mudou, a pergunta seguinte voltaria na hora: espera um pouco.
                    if l.regra.is_some_and(|nova| nova != regra && !Moderacao::conhece(app, &nova)) {
                        std::thread::sleep(ESPERA);
                    }
                    app.state::<Self>().sumir(l.sumidos);
                    Self::receber(app, vez, l.eu, l.pessoas);
                    if let Some(c) = l.convite.filter(|_| Self::vale(app, vez)) {
                        app.state::<Self>().abrir().convite = c.vez;
                        chamada::Chamada::convidar(app, &c.nick, c.visual.as_deref());
                    }
                    // O site religou e esqueceu o que esta pessoa faz.
                    if std::mem::take(&mut tropecos) > 0 {
                        Self::contar(app);
                        chamada::Chamada::conferir(app);
                    }
                }
                // O site conta o que houve: um limite, uma versão nova ou o acesso tirado.
                Err(Falha::SemAcesso) if Moderacao::conferir(app) == Acesso::Liberado => std::thread::sleep(ESPERA),
                Err(falha @ (Falha::SemConta | Falha::SemAcesso)) => {
                    if falha == Falha::SemConta {
                        app.state::<Conta>().esquecer(&passe.bilhete);
                    }
                    let _ = app.emit("acesso", ());
                    Self::largar_tudo(app);
                    return Self::receber(app, vez, None, Vec::new());
                }
                Err(Falha::Outra) => {
                    tropecos += 1;
                    if tropecos == TROPECOS {
                        Self::receber(app, vez, None, Vec::new());
                    }
                    std::thread::sleep((ESPERA * 2u32.saturating_pow(tropecos - 1)).min(MAIOR_ESPERA));
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ativo(nick: &str, musica: bool, chamada: Option<Chamada>) -> Ativo {
        Ativo { nick: nick.into(), visual: None, musica, chamada }
    }

    #[test]
    fn cada_estado_tem_o_seu_neon() {
        use Chamada::{Aberta, Muda};
        let lista = vec![
            ativo("a", false, None),
            ativo("b", true, None),
            ativo("c", false, Some(Aberta)),
            ativo("d", true, Some(Aberta)),
            ativo("e", false, Some(Muda)),
            ativo("f", true, Some(Muda)),
            ativo("g", false, Some(Aberta)),
            ativo("h", true, Some(Aberta)),
        ];
        // O `e` está mudo e o `a` nem está na chamada: dizer que falam não muda nada.
        let falando = ["a", "e", "g", "h"].map(String::from).to_vec();
        let g = Guardado { lista, voz: Some(Voz { mudo: false, falando }), ..Guardado::default() };
        let faz: Vec<_> = g.neons().into_iter().map(|n| n.faz).collect();
        assert_eq!(faz, ["launcher", "musica", "chamada", "musica-chamada", "mudo", "musica-mudo", "falando", "musica-falando"]);
    }

    #[test]
    fn quem_esta_fora_da_chamada_nao_sabe_quem_fala() {
        let g = Guardado { lista: vec![ativo("a", false, Some(Chamada::Aberta))], ..Guardado::default() };
        assert_eq!(g.neons()[0].faz, "chamada");
    }

    #[test]
    fn aparece_sempre_que_esta_no_hotel() {
        let g = Guardado { no_jogo: true, avatar: Some("Lua".into()), voz: Some(Voz { mudo: true, falando: vec![] }), ..Guardado::default() };
        assert_eq!(g.contado(), Contado { mostrar: true, musica: false, chamada: Some(Chamada::Muda) });
        // Com o jogo aberto na tela de entrada, ainda não se sabe com qual avatar.
        assert!(!Guardado { no_jogo: true, ..Guardado::default() }.contado().mostrar && !Guardado::default().contado().mostrar);
    }

    #[test]
    fn fala_a_lingua_do_site() {
        let contado = Contado { mostrar: true, musica: true, chamada: Some(Chamada::Muda) };
        assert_eq!(serde_json::to_string(&contado).expect("json"), r#"{"mostrar":true,"musica":true,"chamada":"muda"}"#);
        let lido: Ativo = serde_json::from_str(r#"{"nick":",Lua","musica":false,"chamada":null}"#).expect("lê");
        assert_eq!(lido, ativo(",Lua", false, None));
    }
}
