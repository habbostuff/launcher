#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod area;
mod canal;
mod chamada;
mod codigo;
mod conta;
mod dados;
mod desvio;
mod jogo;
mod moderacao;
#[cfg(target_os = "macos")]
mod pagina;
mod pedidos;
mod porta;
mod presenca;
mod processo;
mod rosto;
mod rust;
mod sala;
mod site;
mod tocador;

use canal::Canal;
use chamada::{Chamada, Relato};
use conta::{Conferida, Conta};
use jogo::{Fase, Jogo};
use moderacao::{Moderacao, Situacao};
use presenca::Presenca;
use sala::{Retrato, Sala};
use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindowBuilder};
#[cfg(windows)]
use tauri::{Manager, webview::{PermissionKind, PermissionResponse}};
use tocador::Tocador;

const EQUIPE: &str = "mailto:contato@habbostuff.com.br";

#[derive(Serialize)]
struct Agora {
    nick: Option<String>,
    jogo: Fase,
    sala: Retrato,
    ler_quarto: bool,
    /// O que já se sabe sem perguntar ao site: `false` é "ainda não sei".
    liberado: bool,
}

/// Tudo o que a tela precisa para se montar, também depois de recarregar.
#[tauri::command]
fn agora(jogo: State<'_, Jogo>, sala: State<'_, Sala>, conta: State<'_, Conta>) -> Agora {
    let l = dados::ler();
    Agora { liberado: conta.liberado(l.nick.as_deref()), nick: l.nick, jogo: jogo.fase(), sala: sala.retrato(), ler_quarto: l.ler_quarto }
}

#[tauri::command(async)]
fn inicio(app: AppHandle) -> site::Resposta {
    Chamada::conferir(&app);
    site::inicio(dados::ler().nick.as_deref())
}

#[tauri::command(async)]
fn guardar_nick(nick: &str, app: AppHandle) -> Result<String, String> {
    let nick = dados::limpar_nick(nick).ok_or("Escreva o nick igual ao do jogo, com pontos e traços.")?;
    let antes = dados::ler();
    // Música e chamada seguem no nome do habbo que as abriu: outro habbo começa do zero.
    if antes.nick.as_ref() != Some(&nick) {
        Presenca::largar_tudo(&app);
    }
    dados::guardar(&dados::Lembrado { nick: Some(nick.clone()), ..antes })?;
    Presenca::recomecar(&app);
    Ok(nick)
}

#[tauri::command(async)]
fn ler_quarto(ligado: bool, canal: State<'_, Canal>) -> Result<(), String> {
    dados::guardar(&dados::Lembrado { ler_quarto: ligado, ..dados::ler() })?;
    canal.ligar(ligado);
    Ok(())
}

#[tauri::command(async)]
fn acesso(moderacao: State<'_, Moderacao>, app: AppHandle) -> Situacao {
    moderacao.situacao(Moderacao::conferir(&app))
}

#[tauri::command(async)]
fn entendi(id: u32, app: AppHandle) {
    Moderacao::leu(&app, id);
}

#[tauri::command(async)]
fn falar_com_a_equipe() -> Result<(), String> {
    processo::abrir_no_navegador(EQUIPE)
}

#[tauri::command(async)]
fn baixar_o_novo() -> Result<(), String> {
    processo::abrir_no_navegador(&format!("{}/baixar", site::endereco()))
}

#[tauri::command(async)]
fn pedir_codigo(conta: State<'_, Conta>) -> Result<String, String> {
    conta.pedir(&dados::ler().nick.ok_or("sem nick")?)
}

#[tauri::command(async)]
fn conferir_missao(conta: State<'_, Conta>, app: AppHandle) -> Result<Conferida, String> {
    let conferida = conta.conferir()?;
    if conferida == Conferida::Certo {
        Presenca::recomecar(&app);
    }
    Ok(conferida)
}

#[tauri::command(async)]
fn na_voz(voz: Relato, problema: Option<&str>, app: AppHandle) {
    Chamada::contar(&app, voz, problema);
}

#[tauri::command(async)]
fn voz_caiu(porque: Option<&str>, app: AppHandle) {
    Chamada::caiu(&app, porque);
}

#[tauri::command]
fn jogar(app: AppHandle, jogo: State<'_, Jogo>, conta: State<'_, Conta>) {
    if conta.liberado(dados::ler().nick.as_deref()) {
        jogo.jogar(&app);
    }
}

#[tauri::command]
fn cancelar(app: AppHandle, jogo: State<'_, Jogo>) {
    jogo.cancelar(&app);
}

#[tauri::command]
fn colar(texto: &str, jogo: State<'_, Jogo>) -> bool {
    jogo.colar(texto)
}

#[tauri::command(async)]
fn entrada_da_voz(app: AppHandle) -> Result<site::Entrada, String> {
    site::entrada_da_voz(&Presenca::quem(&app).ok_or("sem conta")?)
}

#[tauri::command(async)]
fn abrir_pessoa(nick: &str) -> Result<(), String> {
    processo::abrir_no_navegador(&site::pagina_de(nick)?)
}

/// Links da tela abrem no navegador, e só os do site do Habbo.
#[tauri::command(async)]
fn abrir_link(url: &str) -> Result<(), String> {
    let do_habbo = tauri::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("www.habbo.com.br"));
    if do_habbo { processo::abrir_no_navegador(url) } else { Err("Este link não é do Habbo.".into()) }
}

fn janela_principal(app: &AppHandle) -> tauri::Result<()> {
    let janela = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
    // No Windows a pergunta do microfone apareceria aqui, atrás do jogo. Quem abre o microfone é sempre um clique na chamada.
    #[cfg(windows)]
    let janela = janela.additional_browser_args(tocador::NAVEGADOR).on_permission_request(|_, qual| match qual {
        PermissionKind::Microphone => PermissionResponse::Allow,
        _ => PermissionResponse::Default,
    });
    #[cfg_attr(not(windows), expect(unused_variables))]
    let janela = janela.build()?;
    #[cfg(windows)]
    {
        Tocador::preparar(app);
        let app = app.clone();
        // O tocador é uma janela deste programa: sem isto, ele ficaria aberto sozinho.
        janela.on_window_event(move |e| {
            if matches!(e, tauri::WindowEvent::Destroyed) {
                app.state::<Tocador>().fechar();
            }
        });
    }
    Ok(())
}

fn main() {
    let app = tauri::Builder::default();
    #[cfg(windows)]
    let app = app.register_asynchronous_uri_scheme_protocol(tocador::PAGINA, tocador::atender);
    app
        .manage(Jogo::default())
        .manage(Sala::default())
        .manage(Canal::default())
        .manage(Tocador::default())
        .manage(Conta::default())
        .manage(Moderacao::default())
        .manage(Presenca::default())
        .manage(Chamada::default())
        .invoke_handler(tauri::generate_handler![agora, inicio, guardar_nick, ler_quarto, jogar, cancelar, colar, abrir_link, abrir_pessoa, entrada_da_voz, acesso, entendi, falar_com_a_equipe, baixar_o_novo, pedir_codigo, conferir_missao, na_voz, voz_caiu])
        .setup(|app| {
            janela_principal(app.handle())?;
            Jogo::acompanhar(app.handle());
            Sala::acompanhar(app.handle());
            Canal::acompanhar(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("o launcher não abriu");
}
