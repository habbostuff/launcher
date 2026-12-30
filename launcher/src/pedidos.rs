//! O que o jogo pede ao launcher: o retrato de quem foi clicado, a página da pessoa, o tocador e a chamada.
//! Nada disto roda na linha que escuta o jogo: site lento não atrasa o jogo.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::canal::Canal;
use crate::chamada::{Chamada, Ordem, Vista};
use crate::moderacao::{Moderacao, NoJogo, Parte};
use crate::presenca::{Neon, Presenca};
use crate::sala::Sala;
use crate::tocador::{Aviso, Tocador};
use crate::{processo, rosto, site};

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Pedido {
    Quem { nick: String, escala: u32 },
    Pagina { nick: String },
    /// Clicaram no rádio da barra: abre ou fecha.
    Tocador,
    Chamada(Ordem),
    /// Fecharam a janela com o recado da equipe.
    Entendi { id: u32 },
    /// O jogo se ligou ou se foi. Ele não escreve isto: é o canal que avisa.
    #[serde(skip)]
    Chegou,
    #[serde(skip)]
    Foi,
    /// Com que habbo a pessoa está jogando. Vem junto com o quarto, mesmo com a leitura dele desligada.
    #[serde(skip)]
    Jogando {
        nick: String,
    },
}

/// O que o launcher conta ao jogo.
#[derive(Debug, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Resposta<'a> {
    Retrato { nick: &'a str, arquivo: &'a str },
    /// `altura` é o que ele ocupa por cima do jogo: a chamada vai logo abaixo.
    Tocador { aberto: bool, altura: u32 },
    /// Todos os neons de uma vez: quem não está na lista fica sem.
    Neons { pessoas: &'a [Neon] },
    /// Quem o jogo deixa de mostrar, todos de uma vez.
    Sumidos { nicks: &'a [String] },
    Chamada(&'a Vista),
    SemChamada,
    Falando { nicks: &'a [String] },
    /// Uma frase curta, que o painel da chamada mostra por alguns segundos.
    Recado { texto: &'a str },
    Convite { nick: &'a str, visual: Option<&'a str> },
    /// O que a equipe decidiu, numa janela. Com `fecha_em`, ela conta os segundos e o jogo fecha.
    Medida(NoJogo<'a>),
    /// Desfeito, ou lido no launcher: a janela some.
    SemMedida,
    /// O que a pessoa não pode usar, com o texto que aparece no lugar.
    Travas { chamada: Option<&'a str>, musica: Option<&'a str> },
}

fn retrato(app: &AppHandle, nick: &str, escala: u32) -> Result<(), String> {
    let conhecida = app.state::<Sala>().figurinha(nick);
    let figurinha = match conhecida {
        Some(sabida) => sabida,
        None => site::do_quarto(&[nick.to_owned()])?.pop(),
    };
    if let Some(f) = figurinha {
        app.state::<Canal>().responder(&Resposta::Retrato { nick, arquivo: &rosto::preparar(&f, escala)? });
    }
    Ok(())
}

/// Sem o tocador neste app, o jogo não fica sabendo dele e não mostra o botão.
fn contar_do_tocador(app: &AppHandle) {
    let tocador = app.state::<Tocador>();
    if tocador.existe() {
        app.state::<Canal>().responder(&Resposta::Tocador { aberto: tocador.aberto(), altura: tocador.altura() });
    }
}

pub fn atender(app: &AppHandle, pedido: Pedido) {
    match pedido {
        Pedido::Quem { nick, escala } => {
            let app = app.clone();
            // Sem retrato a ficha fica como sempre foi: o erro não precisa chegar ao jogo.
            std::thread::spawn(move || retrato(&app, &nick, escala));
        }
        Pedido::Pagina { nick } => {
            std::thread::spawn(move || site::pagina_de(&nick).and_then(|p| processo::abrir_no_navegador(&p)));
        }
        Pedido::Tocador => {
            let Ok(passe) = Presenca::passe(app) else { return };
            if app.state::<Moderacao>().tirou(Parte::Musica) {
                return;
            }
            let (dono, ouvinte) = (app.clone(), app.clone());
            app.state::<Tocador>().alternar(
                &passe,
                move || contar_do_tocador(&dono),
                move |aviso| match aviso {
                    Aviso::Tocando(sim) => Presenca::tocando(&ouvinte, sim),
                    Aviso::Altura => contar_do_tocador(&ouvinte),
                },
            );
            contar_do_tocador(app);
        }
        Pedido::Chamada(ordem) => Chamada::atender(app, ordem),
        Pedido::Entendi { id } => Moderacao::leu(app, id),
        Pedido::Chegou => {
            Moderacao::no_jogo(app);
            contar_do_tocador(app);
            Chamada::no_jogo(app);
            Presenca::no_jogo(app, true);
        }
        Pedido::Jogando { nick } => Presenca::jogando(app, nick),
        Pedido::Foi => {
            app.state::<Tocador>().fechar();
            // Sem os botões do jogo, ninguém fica com o microfone aberto sem ver.
            Chamada::sair(app);
            Presenca::no_jogo(app, false);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entende_o_que_o_jogo_escreve() {
        let ler = |l: &str| serde_json::from_str::<Pedido>(l).ok();
        assert_eq!(ler(r#"{"tipo":"quem","nick":",Sol","escala":2}"#), Some(Pedido::Quem { nick: ",Sol".into(), escala: 2 }));
        assert_eq!(ler(r#"{"tipo":"pagina","nick":"Lua"}"#), Some(Pedido::Pagina { nick: "Lua".into() }));
        assert_eq!(ler(r#"{"tipo":"tocador"}"#), Some(Pedido::Tocador));
        assert_eq!(ler(r#"{"tipo":"entendi","id":12}"#), Some(Pedido::Entendi { id: 12 }));
        for (linha, ordem) in [
            (r#"{"tipo":"chamada","faz":"entrar"}"#, Ordem::Entrar),
            (r#"{"tipo":"chamada","faz":"sair"}"#, Ordem::Sair),
            (r#"{"tipo":"chamada","faz":"microfone","ligado":true}"#, Ordem::Microfone { ligado: true }),
            (r#"{"tipo":"chamada","faz":"som","ligado":false}"#, Ordem::Som { ligado: false }),
            (r#"{"tipo":"chamada","faz":"volume","volume":70}"#, Ordem::Volume { volume: 70 }),
            (r#"{"tipo":"chamada","faz":"calar","nick":",Sol","sim":true}"#, Ordem::Calar { nick: ",Sol".into(), sim: true }),
            (r#"{"tipo":"chamada","faz":"chamar","nick":"Lua"}"#, Ordem::Chamar { nick: "Lua".into() }),
        ] {
            assert_eq!(ler(linha), Some(Pedido::Chamada(ordem)), "{linha}");
        }
        assert_eq!(ler(r#"{"tipo":"chamada","faz":"gritar"}"#), None);
        assert_eq!([r#"{"tipo":"nada"}"#, r#"{"tipo":"chegou"}"#, r#"{"tipo":"foi"}"#].map(ler), [None, None, None]);
    }

    #[test]
    fn escreve_o_que_o_jogo_entende() {
        let texto = |r: &Resposta| serde_json::to_string(r).expect("json");
        assert_eq!(texto(&Resposta::Retrato { nick: "Lua", arquivo: "a-2x.png" }), r#"{"tipo":"retrato","nick":"Lua","arquivo":"a-2x.png"}"#);
        assert_eq!(texto(&Resposta::Tocador { aberto: true, altura: 29 }), r#"{"tipo":"tocador","aberto":true,"altura":29}"#);
        assert_eq!(texto(&Resposta::SemChamada), r#"{"tipo":"sem_chamada"}"#);
        assert_eq!(texto(&Resposta::Sumidos { nicks: &["Lua".into()] }), r#"{"tipo":"sumidos","nicks":["Lua"]}"#);
        assert_eq!(texto(&Resposta::SemMedida), r#"{"tipo":"sem_medida"}"#);
        assert_eq!(texto(&Resposta::Travas { chamada: Some("Volta"), musica: None }), r#"{"tipo":"travas","chamada":"Volta","musica":null}"#);
        assert_eq!(texto(&Resposta::Falando { nicks: &["Lua".into()] }), r#"{"tipo":"falando","nicks":["Lua"]}"#);
        assert_eq!(texto(&Resposta::Recado { texto: "Chamando Lua" }), r#"{"tipo":"recado","texto":"Chamando Lua"}"#);
        assert_eq!(texto(&Resposta::Convite { nick: "Lua", visual: None }), r#"{"tipo":"convite","nick":"Lua","visual":null}"#);
    }
}
