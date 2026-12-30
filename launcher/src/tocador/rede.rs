//! O que o tocador do Windows conversa com o nosso site e com o YouTube. No Mac, quem faz isto é o próprio tocador.
#![cfg_attr(not(windows), allow(dead_code))]

use std::io::{BufRead, BufReader};
use std::time::Duration;

use serde_json::Value;
use tauri::Url;

use crate::site::{self, PRAZO, Passe};

/// O site dá sinal de vida a cada 25 s: passou disto calado, a ligação morreu.
const SILENCIO: Duration = Duration::from_secs(60);
const ESPERA: Duration = Duration::from_secs(1);
const MAIOR_ESPERA: Duration = Duration::from_secs(30);
const MAIOR_BUSCA: usize = 80;

/// Fica na sala enquanto `vale`. Cada mudança chega inteira; `None` é a ligação caída, e ele tenta de novo sozinho.
pub fn ouvir(base: &str, passe: &Passe, vale: impl Fn() -> bool, chegou: impl Fn(Option<&str>)) {
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_per_read(Some(SILENCIO))
        .build()
        .into();
    let mut espera = ESPERA;
    while vale() {
        if let Ok(volta) = passe.assinar(agente.get(format!("{base}/api/juntos"))).call() {
            for linha in BufReader::new(volta.into_body().into_reader()).lines().map_while(Result::ok) {
                if !vale() {
                    return;
                }
                if let Some(aviso) = linha.strip_prefix("data: ") {
                    espera = ESPERA;
                    chegou(Some(aviso));
                }
            }
        }
        if !vale() {
            return;
        }
        chegou(None);
        std::thread::sleep(espera);
        espera = (espera * 2).min(MAIOR_ESPERA);
    }
}

/// Avisa o site que esta pessoa parou de ouvir: ele fecha a ligação na hora, em vez de a contar por mais um tempo.
pub fn sair(passe: &Passe) {
    let _ = passe.assinar(site::agente_com(PRAZO).delete(format!("{}/api/juntos", site::endereco()))).call();
}

/// O que o outro lado disse, mesmo recusando. Erro é só não ter havido resposta.
fn dito(volta: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, ()> {
    let corpo = volta.map_err(drop)?.into_body().read_json().unwrap_or(Value::Null);
    Ok(if corpo.is_object() { corpo } else { Value::Object(serde_json::Map::new()) })
}

/// Pedir, tirar, votar. A ação já vem escrita pela página, e o site confere tudo.
pub fn agir(passe: &Passe, acao: &str) -> Result<Value, ()> {
    let pedido = passe.assinar(site::agente_com(PRAZO).post(format!("{}/api/juntos", site::endereco())));
    dito(pedido.header("content-type", "application/json").send(acao))
}

pub fn buscar(passe: &Passe, texto: &str) -> Result<Value, ()> {
    let texto: String = texto.chars().take(MAIOR_BUSCA).collect();
    dito(passe.assinar(site::agente_com(PRAZO).get(format!("{}/api/musicas", site::endereco())).query("q", texto)).call())
}

/// Nome e canal de um vídeo, pelo serviço público do YouTube. Não precisa de chave nem gasta busca.
pub fn do_video(id: &str) -> Result<Value, ()> {
    dito(site::agente_com(PRAZO).get(endereco_do_video(id).ok_or(())?.as_str()).call())
}

fn endereco_do_video(id: &str) -> Option<Url> {
    let certo = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let video = format!("https://www.youtube.com/watch?v={id}");
    Url::parse_with_params("https://www.youtube.com/oembed", [("format", "json"), ("url", &video)]).ok().filter(|_| certo)
}

#[cfg(test)]
mod testes {
    use std::cell::{Cell, RefCell};
    use std::io::Write;
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn ouve_a_sala_e_percebe_quando_ela_cai() {
        let site = TcpListener::bind("127.0.0.1:0").expect("site");
        let base = format!("http://{}", site.local_addr().expect("endereço"));
        let pedido = std::thread::spawn(move || {
            let (mut quem, _) = site.accept().expect("chegou");
            let pedido: Vec<_> = BufReader::new(&quem).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
            write!(quem, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\ndata: {{\"vez\":1}}\n\n: \n\ndata: {{\"vez\":2}}\n\n").expect("escreveu");
            pedido.join("\n").to_lowercase()
        });
        let (ouvido, caiu) = (RefCell::new(Vec::new()), Cell::new(false));
        let passe = Passe { bilhete: "abc".into(), avatar: Some(",Sól".into()) };
        ouvir(&base, &passe, || !caiu.get(), |aviso| {
            caiu.set(aviso.is_none());
            ouvido.borrow_mut().push(aviso.map(str::to_owned));
        });
        assert_eq!(ouvido.into_inner(), [Some(r#"{"vez":1}"#.to_owned()), Some(r#"{"vez":2}"#.to_owned()), None]);
        let pedido = pedido.join().expect("site");
        assert!(pedido.starts_with("get /api/juntos ") && pedido.contains("cookie: hs_sessao=abc") && pedido.contains("hs-avatar: %2cs%c3%b3l"), "{pedido}");
    }

    #[test]
    fn so_pergunta_por_um_video_de_verdade() {
        let certo = endereco_do_video("dQw4w9WgXcQ").expect("vale");
        assert_eq!(certo.query_pairs().find(|(n, _)| n == "url").map(|(_, v)| v.into_owned()).as_deref(), Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        for ruim in ["", "curto", "dQw4w9WgXcQ&x=1", "dQw4w9WgXc/"] {
            assert!(endereco_do_video(ruim).is_none(), "{ruim}");
        }
    }
}
