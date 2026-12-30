//! O que vem do HabboStuff: as figurinhas e as notícias. Se o site estiver fora do ar, vale o que guardamos da última vez.

use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::dados;
use crate::moderacao::Ficha;
use crate::presenca::{Ativo, Contado};

/// Os instaladores já saem com o endereço do site (HABBOSTUFF_SITE, na montagem). Sem ele, é o deste computador.
const ENDERECO: &str = match option_env!("HABBOSTUFF_SITE") {
    Some(site) => site,
    None => "http://127.0.0.1:4310",
};
/// Para testar com outro sem montar de novo. É também por aqui que o tocador do Mac recebe o nosso.
pub const OUTRO_ENDERECO: &str = "HABBOSTUFF_URL";
/// A língua que este launcher fala com o site. Sobe quando uma mudança pede que todos atualizem: o site recusa as de antes.
pub const VERSAO: &str = "2";
const NOTICIAS_NA_TELA: usize = 3;
const NICKS_POR_PEDIDO: usize = 200;
const MAIOR_IMAGEM: u64 = 3 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Figurinha {
    pub nick: String,
    pub endereco: String,
    pub largura: u32,
    pub altura: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Noticia {
    pub titulo: String,
    pub endereco: String,
    #[serde(default)]
    pub tipo: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inicio {
    pub figurinhas: Vec<Figurinha>,
    pub noticias: Vec<Noticia>,
    pub eu: Option<Figurinha>,
    /// De quem é a figurinha `eu`: trocou de nick, a guardada não serve.
    pub nick: Option<String>,
    /// Quando isto foi lido, em segundos. Só aparece na tela se o site estiver fora do ar.
    pub lido_em: u64,
}

#[derive(Serialize)]
pub struct Resposta {
    pub no_ar: bool,
    #[serde(flatten)]
    pub inicio: Inicio,
}

pub fn endereco() -> String {
    std::env::var(OUTRO_ENDERECO).ok().filter(|u| seguro(u)).unwrap_or_else(|| ENDERECO.into())
}

/// Fora deste computador, só https.
pub fn seguro(url: &str) -> bool {
    tauri::Url::parse(url).is_ok_and(|u| u.scheme() == "https" || (u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost"))))
}

/// A página de alguém no HabboStuff, com o nick no lugar certo do endereço.
pub fn pagina_de(nick: &str) -> Result<String, String> {
    tauri::Url::parse_with_params(&endereco(), [("a", nick)]).map(Into::into).map_err(|e| e.to_string())
}

pub fn agente_com(prazo: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(prazo))
        .build()
        .into()
}

fn agente() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}

fn ler<T: serde::de::DeserializeOwned>(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<T, String> {
    r.map_err(|e| e.to_string())?.into_body().read_json().map_err(|e| e.to_string())
}

/// Imagem só entra na tela se vier por https; endereço do próprio site só existe no computador do dono.
fn so_da_nuvem(lista: Vec<Figurinha>) -> Vec<Figurinha> {
    lista.into_iter().filter(|f| f.endereco.starts_with("https://")).collect()
}

fn do_site(nick: Option<&str>) -> Result<Inicio, String> {
    #[derive(Deserialize)]
    struct Uma {
        figurinha: Option<Figurinha>,
    }
    let (base, agente) = (endereco(), agente());
    let (inicio, eu) = std::thread::scope(|s| {
        let meu = s.spawn(|| match nick {
            Some(n) => ler::<Uma>(agente.get(format!("{base}/api/figurinha")).query("nick", n).call()).map(|u| u.figurinha),
            None => Ok(None),
        });
        let inicio = ler::<Inicio>(agente.get(format!("{base}/api/inicio")).call());
        (inicio, meu.join().unwrap_or_else(|_| Err("a leitura parou".into())))
    });
    let mut inicio = inicio?;
    inicio.figurinhas = so_da_nuvem(inicio.figurinhas);
    inicio.noticias.retain(|n| n.endereco.starts_with("https://www.habbo.com.br/"));
    inicio.noticias.truncate(NOTICIAS_NA_TELA);
    inicio.eu = so_da_nuvem(eu?.into_iter().collect()).pop();
    inicio.nick = nick.map(Into::into);
    inicio.lido_em = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Ok(inicio)
}

/// Por onde entrar na chamada. O passe vale poucos minutos e só para o habbo confirmado.
#[derive(Serialize, Deserialize)]
pub struct Entrada {
    endereco: String,
    passe: String,
}

pub fn tem_voz() -> bool {
    #[derive(Deserialize)]
    struct Tem {
        voz: bool,
    }
    ler::<Tem>(agente().get(format!("{}/api/voz", endereco())).call()).is_ok_and(|t| t.voz)
}

pub fn entrada_da_voz(passe: &Passe) -> Result<Entrada, String> {
    let pedido = passe.assinar(agente().post(format!("{}/api/voz", endereco())));
    let entrada: Entrada = ler(pedido.send_empty())?;
    let certo = tauri::Url::parse(&entrada.endereco).is_ok_and(|u| u.scheme() == "wss" || (u.scheme() == "ws" && u.host_str() == Some("127.0.0.1")));
    if certo { Ok(entrada) } else { Err("endereço de voz sem proteção".into()) }
}

const SESSAO: &str = "hs_sessao";
const PEDIDO: &str = "hs_pedido";
pub const PRAZO: Duration = Duration::from_secs(15);
/// O site segura a pergunta por até 25 s; passou disto, a ligação morreu.
const PRAZO_DA_PRESENCA: Duration = Duration::from_secs(40);

type Volta = ureq::http::Response<ureq::Body>;

/// O valor de um cookie que o site mandou guardar. Vazio é o site mandando esquecer.
fn cookie(volta: &Volta, nome: &str) -> Option<String> {
    let valores = volta.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok());
    valores.filter_map(|v| v.split(';').next()?.split_once('=')).find(|(n, v)| *n == nome && !v.is_empty()).map(|(_, v)| v.to_owned())
}

fn corpo(volta: Volta) -> serde_json::Value {
    volta.into_body().read_json().unwrap_or_default()
}

/// Um código para colar na missão, e o bilhete que o prende a este launcher.
pub fn pedir_codigo(nick: &str) -> Result<(String, String), String> {
    let volta = agente_com(PRAZO).post(format!("{}/api/conta/codigo", endereco())).send_json(json!({ "nick": nick }));
    let volta = volta.map_err(|_| "O HabboStuff não respondeu. Tente daqui a pouco.")?;
    let bilhete = cookie(&volta, PEDIDO);
    let corpo = corpo(volta);
    match (corpo["codigo"].as_str(), bilhete) {
        (Some(codigo), Some(bilhete)) => Ok((codigo.to_owned(), bilhete)),
        _ => Err(match corpo["erro"].as_str() {
            Some("limite") => "Foram códigos demais por agora. Tente daqui a uma hora.",
            Some("jogador" | "nick_invalido") => "Não achei este habbo. Confira o nick.",
            _ => "O Habbo não respondeu. Tente daqui a pouco.",
        }
        .into()),
    }
}

pub enum Missao {
    Achou { sessao: String },
    NaoAchou { missao: String },
    Cedo { espera: u64 },
    Venceu,
}

pub fn conferir_missao(bilhete: &str) -> Result<Missao, String> {
    let pedido = agente_com(PRAZO).post(format!("{}/api/conta/conferir", endereco())).header("cookie", format!("{PEDIDO}={bilhete}"));
    let volta = pedido.send_empty().map_err(|_| "O HabboStuff não respondeu. Tente daqui a pouco.")?;
    let (status, sessao) = (volta.status().as_u16(), cookie(&volta, SESSAO));
    let corpo = corpo(volta);
    match (status, sessao) {
        (200, Some(sessao)) => Ok(Missao::Achou { sessao }),
        (200, None) => Ok(Missao::NaoAchou { missao: corpo["missao"].as_str().unwrap_or_default().to_owned() }),
        (429, _) => Ok(Missao::Cedo { espera: corpo["esperaS"].as_u64().unwrap_or(10) }),
        (404, _) => Ok(Missao::Venceu),
        (409, _) => Err("Este nick mudou de dono. Confira o nick.".into()),
        _ => Err("O Habbo não respondeu. Tente daqui a pouco.".into()),
    }
}

#[derive(Debug, PartialEq)]
pub enum Falha {
    SemConta,
    /// Provou o habbo, mas não pode usar isto agora: quem diz o motivo é o `acesso`.
    SemAcesso,
    Outra,
}

#[derive(Debug, Deserialize)]
pub struct Presentes {
    pub versao: u64,
    /// Com que nick esta pessoa aparece para os outros.
    #[serde(default)]
    pub eu: Option<String>,
    pub pessoas: Vec<Ativo>,
    #[serde(default)]
    pub convite: Option<Convite>,
    /// Quem a equipe tirou da tela de todos.
    #[serde(default)]
    pub sumidos: Vec<String>,
    /// Muda quando a equipe mexe no que esta pessoa pode.
    #[serde(default)]
    pub regra: Option<String>,
}

/// Quem faz o pedido: a sessão da conta confirmada e o avatar com que a pessoa está no jogo, que é o que os outros veem.
#[derive(Debug, Clone, PartialEq)]
pub struct Passe {
    pub bilhete: String,
    pub avatar: Option<String>,
}

impl Passe {
    pub fn assinar<T>(&self, pedido: ureq::RequestBuilder<T>) -> ureq::RequestBuilder<T> {
        let pedido = pedido.header("cookie", format!("{SESSAO}={}", self.bilhete)).header("hs-launcher", VERSAO);
        match &self.avatar {
            Some(nick) => pedido.header("hs-avatar", em_letras_simples(nick)),
            None => pedido,
        }
    }
}

/// Como num endereço: um cabeçalho não leva acento.
pub fn em_letras_simples(nick: &str) -> String {
    nick.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Alguém chamando para a chamada. `vez` cresce a cada convite: quem já viu este não o recebe de novo.
#[derive(Debug, Deserialize)]
pub struct Convite {
    pub vez: u64,
    pub nick: String,
    pub visual: Option<String>,
}

fn da_presenca(volta: Result<Volta, ureq::Error>) -> Result<Volta, Falha> {
    let volta = volta.map_err(|_| Falha::Outra)?;
    match volta.status().as_u16() {
        200 => Ok(volta),
        401 => Err(Falha::SemConta),
        403 => Err(Falha::SemAcesso),
        _ => Err(Falha::Outra),
    }
}

/// O dono do site já liberou este habbo? Quem ainda não foi liberado entra na lista de espera dele. Vem junto o que a equipe
/// decidiu sobre ele.
pub fn acesso(bilhete: &str) -> Result<Ficha, Falha> {
    let passe = Passe { bilhete: bilhete.to_owned(), avatar: None };
    let pedido = passe.assinar(agente_com(PRAZO).get(format!("{}/api/launcher", endereco())));
    da_presenca(pedido.call())?.into_body().read_json().map_err(|_| Falha::Outra)
}

/// A pessoa leu este aviso, ou soube deste limite.
pub fn leu(passe: &Passe, id: u32) -> Result<(), Falha> {
    let pedido = passe.assinar(agente_com(PRAZO).post(format!("{}/api/launcher/lido", endereco())));
    da_presenca(pedido.send_json(json!({ "id": id }))).map(drop)
}

/// Volta quando a lista for outra que não a `versao`, quando chegar um convite depois do `convite`, quando a `regra` já não
/// for a que este launcher conhece, ou depois de 25 s.
pub fn presenca(passe: &Passe, versao: u64, convite: u64, regra: &str) -> Result<Presentes, Falha> {
    let pedido = agente_com(PRAZO_DA_PRESENCA).get(format!("{}/api/presenca", endereco()));
    let pedido = pedido.query("versao", versao.to_string()).query("convite", convite.to_string()).query("regra", regra);
    da_presenca(passe.assinar(pedido).call())?.into_body().read_json().map_err(|_| Falha::Outra)
}

pub fn contar_presenca(passe: &Passe, contado: &Contado) -> Result<(), Falha> {
    let pedido = passe.assinar(agente_com(PRAZO).post(format!("{}/api/presenca", endereco())));
    da_presenca(pedido.send_json(contado)).map(drop)
}

/// O erro já vem pronto para o painel da chamada, que tem pouco espaço.
pub fn chamar(passe: &Passe, nick: &str) -> Result<(), String> {
    let pedido = passe.assinar(agente_com(PRAZO).post(format!("{}/api/chamar", endereco())));
    let volta = pedido.send_json(json!({ "nick": nick })).map_err(|_| "O convite não foi")?;
    if volta.status().is_success() {
        return Ok(());
    }
    Err(match corpo(volta)["erro"].as_str() {
        Some("nao_esta") => "Não está mais aqui",
        Some("ja_esta") => "Já está na chamada",
        Some("calma") => "Espere um pouco",
        _ => "O convite não foi",
    }
    .into())
}

pub fn baixar_imagem(url: &str) -> Result<Vec<u8>, String> {
    let resposta = agente().get(url).call().map_err(|e| e.to_string())?;
    resposta.into_body().with_config().limit(MAIOR_IMAGEM).read_to_vec().map_err(|e| e.to_string())
}

pub fn inicio(nick: Option<&str>) -> Resposta {
    let guardado = dados::pasta().join("inicio.json");
    match do_site(nick) {
        Ok(inicio) => {
            if let Ok(texto) = serde_json::to_vec(&inicio) {
                let _ = dados::gravar_inteiro(&guardado, &texto);
            }
            Resposta { no_ar: true, inicio }
        }
        Err(_) => {
            let mut inicio: Inicio = fs::read(guardado).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            if inicio.nick.as_deref() != nick {
                inicio.eu = None;
            }
            Resposta { no_ar: false, inicio }
        }
    }
}

/// As figurinhas de quem está no quarto. A lista vai no corpo do pedido e o site não a guarda.
pub fn do_quarto(nicks: &[String]) -> Result<Vec<Figurinha>, String> {
    #[derive(Deserialize)]
    struct Varias {
        figurinhas: Vec<Figurinha>,
    }
    let (base, agente) = (endereco(), agente());
    let mut todas = Vec::new();
    for parte in nicks.chunks(NICKS_POR_PEDIDO) {
        let r: Varias = ler(agente.post(format!("{base}/api/figurinhas")).send_json(json!({ "nicks": parte })))?;
        todas.extend(so_da_nuvem(r.figurinhas));
    }
    Ok(todas)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn fora_deste_computador_so_https() {
        for bom in ["https://habbostuff.com.br", "http://127.0.0.1:4310", "http://localhost:4310"] {
            assert!(seguro(bom), "{bom}");
        }
        for ruim in ["http://habbostuff.com.br", "http://127.0.0.1.outro.site", "file:///etc/hosts", "nada"] {
            assert!(!seguro(ruim), "{ruim}");
        }
    }

    #[test]
    fn nick_estranho_nao_quebra_o_endereco() {
        assert_eq!(pagina_de(",Let&b=1 #").expect("endereço"), format!("{}/?a=%2CLet%26b%3D1+%23", endereco()));
    }

    #[test]
    fn le_a_resposta_do_site_e_ignora_o_que_nao_usa() {
        let i: Inicio = serde_json::from_str(
            r##"{"hoje":"2026-12-27","placar":{"vistos":1},"figurinhas":[{"nick":"Lua","endereco":"https://r/a.webp","largura":3,"altura":8,"cor":"#fff","dia":"2026-12-27"}],
                "noticias":[{"titulo":"T","endereco":"https://www.habbo.com.br/community/article/1/t","tipo":"evento","dia":"2026-12-01"}]}"##,
        )
        .expect("lê");
        assert_eq!((i.figurinhas.len(), i.noticias.len(), i.eu), (1, 1, None));
    }

    #[test]
    fn imagem_fora_da_nuvem_nao_entra() {
        let f = |e: &str| Figurinha { nick: "a".into(), endereco: e.into(), largura: 1, altura: 1 };
        assert_eq!(so_da_nuvem(vec![f("/retrato/a.webp"), f("https://r/a.webp"), f("javascript:1")]), vec![f("https://r/a.webp")]);
    }
}
