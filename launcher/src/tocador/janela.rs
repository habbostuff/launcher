//! O tocador no Windows: uma janela deste próprio launcher, sem moldura, presa ao canto de cima da janela do jogo.
//! Ela não é "filha" da janela do jogo de propósito: isso amarraria o teclado dos dois programas um ao outro.

use std::borrow::Cow;
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::http::{Method, Request, Response, StatusCode, header};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EnumWindows, GW_HWNDPREV, GWL_EXSTYLE, GetClientRect,
    GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible, KillTimer, MSG,
    OBJID_WINDOW, PostThreadMessageW, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetTimer, SetWindowPos,
    WINEVENT_OUTOFCONTEXT, WM_APP, WS_EX_TOPMOST,
};

use super::{Aviso, rede};
use crate::site::{self, Passe};
use crate::{dados, processo};

/// O endereço da página, servida por este programa: nada vai para a rede.
pub const PAGINA: &str = "tocador";
const ORIGEM: &str = "http://tocador.localhost";
const TEXTO: &str = include_str!(concat!(env!("OUT_DIR"), "/tocador.html"));
const REGRAS: &str = "default-src 'none'; script-src 'unsafe-inline' https://www.youtube.com https://s.ytimg.com; style-src 'unsafe-inline'; font-src data:; \
    img-src data: https://i.ytimg.com; frame-src https://www.youtube.com https://www.youtube-nocookie.com; connect-src 'self'; base-uri 'none'; form-action 'none'";
/// O que a página pede ao programa. No Mac o próprio sistema oferece este caminho.
/// Avisos do mesmo tipo saem um depois do outro: "parei de escrever" não pode passar na frente de "comecei". Buscas não esperam por nada.
const HOSPEDE: &str = "const vezes = {}; window.hospede = new Proxy({}, { get: (_, nome) => ({ postMessage: (corpo) => { \
    const pedir = async () => { const r = await fetch('/' + nome, { method: 'POST', body: JSON.stringify(corpo) }); if (!r.ok) throw new Error(nome); return r.json(); }; \
    return ['musica', 'buscar', 'agir'].includes(nome) ? pedir() : (vezes[nome] = (vezes[nome] ?? Promise.resolve()).then(pedir, pedir)); } }) });";

/// As janelas deste programa dividem o mesmo navegador, e ele só aceita isso se todas pedirem igual.
/// Coberto pelo jogo, o launcher continua cuidando da chamada: por isso ele não pode ser posto para dormir.
pub const NAVEGADOR: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --autoplay-policy=no-user-gesture-required \
    --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows";

/// A distância do canto do jogo, já sem o contorno que a página desenha.
const VAO: f64 = 3.0;
const DPI_NORMAL: f64 = 96.0;
const CALMO: u32 = 250;
const COM_PRESSA: u32 = 40;
/// Cresce antes do movimento e só encolhe depois dele: a janela muda de tamanho uma vez, não a cada quadro.
const ENCOLHE_EM: Duration = Duration::from_millis(200);
/// Minimizado, a música para: o YouTube não deixa tocar assim.
const PAUSA_EM: Duration = Duration::from_millis(1500);

type AoFechar = Box<dyn FnOnce() + Send>;
type AoMudar = Arc<dyn Fn(Aviso) + Send + Sync>;
type Tamanho = (f64, f64);

struct Aberto {
    passe: Passe,
    ao_fechar: AoFechar,
    ao_mudar: AoMudar,
    pronto: bool,
    escrevendo: bool,
    na_sala: bool,
    /// Muda quando a pessoa liga ou desliga a música: a escuta antiga percebe e termina.
    escuta: u64,
    tamanho: Tamanho,
    quadro: Tamanho,
    mudou_em: Instant,
    /// Quem mexe na janela, para ser acordado quando a página muda.
    seguidor: u32,
    jogo: isize,
}

#[derive(Default)]
struct Estado {
    aberto: Option<Aberto>,
    /// Cada tocador aberto tem o seu número, que está também no nome da janela.
    vez: u64,
}

#[derive(Default)]
pub struct Tocador {
    app: OnceLock<AppHandle>,
    estado: Mutex<Estado>,
}

fn nome(vez: u64) -> String {
    format!("tocador-{vez}")
}

impl Tocador {
    pub fn preparar(app: &AppHandle) {
        let _ = app.state::<Self>().app.set(app.clone());
    }

    fn abrir(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Mexe no tocador, se ainda for o desta vez.
    fn com<T>(&self, vez: u64, fazer: impl FnOnce(&mut Aberto) -> T) -> Option<T> {
        let mut g = self.abrir();
        if g.vez == vez { g.aberto.as_mut().map(fazer) } else { None }
    }

    pub fn existe(&self) -> bool {
        self.app.get().is_some()
    }

    pub fn aberto(&self) -> bool {
        self.abrir().aberto.is_some()
    }

    /// Quanto ele ocupa por cima do jogo; zero enquanto não aparece.
    pub fn altura(&self) -> u32 {
        self.abrir().aberto.as_ref().map_or(0, |a| a.tamanho.1 as u32)
    }

    pub fn fechar(&self) {
        let vez = self.abrir().vez;
        self.encerrar(vez);
    }

    fn encerrar(&self, vez: u64) {
        let mut g = self.abrir();
        let Some(aberto) = (g.vez == vez).then(|| g.aberto.take()).flatten() else { return };
        drop(g);
        if let Some(janela) = self.app.get().and_then(|app| app.get_webview_window(&nome(vez))) {
            let _ = janela.destroy();
        }
        if aberto.na_sala {
            std::thread::spawn(move || rede::sair(&aberto.passe));
        }
        (aberto.ao_mudar)(Aviso::Tocando(false));
        (aberto.ao_fechar)();
    }

    /// `ao_fechar` é chamado quando o tocador some, por qualquer motivo. `ao_mudar`, quando a música começa ou para e quando o tamanho muda.
    pub fn alternar(&self, passe: &Passe, ao_fechar: impl FnOnce() + Send + 'static, ao_mudar: impl Fn(Aviso) + Send + Sync + 'static) {
        if self.aberto() {
            return self.fechar();
        }
        let Some(app) = self.app.get() else { return };
        let mut g = self.abrir();
        g.vez += 1;
        let vez = g.vez;
        g.aberto = Some(Aberto {
            passe: passe.clone(),
            ao_fechar: Box::new(ao_fechar),
            ao_mudar: Arc::new(ao_mudar),
            pronto: false,
            escrevendo: false,
            na_sala: false,
            escuta: 0,
            tamanho: (0.0, 0.0),
            quadro: (0.0, 0.0),
            mudou_em: Instant::now(),
            seguidor: 0,
            jogo: 0,
        });
        drop(g);
        match montar(app, vez) {
            Ok(janela) => {
                let dono = app.clone();
                janela.on_window_event(move |e| {
                    if matches!(e, WindowEvent::Destroyed) {
                        dono.state::<Self>().encerrar(vez);
                    }
                });
                let app = app.clone();
                std::thread::spawn(move || seguir(&app, &janela, vez));
            }
            Err(_) => self.encerrar(vez),
        }
    }

    /// O que a página pede. `Err`: não deu, e ela mostra o próprio aviso.
    fn pedir(&self, app: &AppHandle, vez: u64, oque: &str, corpo: &Value) -> Result<Value, ()> {
        match oque {
            "tamanho" => {
                let lado = |i: usize| corpo[i].as_f64().filter(|v| (1.0..=2000.0).contains(v)).ok_or(());
                let novo = (lado(0)?, lado(1)?);
                let ao_mudar = self.com(vez, |a| {
                    a.tamanho = novo;
                    a.quadro = (a.quadro.0.max(novo.0), a.quadro.1.max(novo.1));
                    a.mudou_em = Instant::now();
                    Arc::clone(&a.ao_mudar)
                });
                // O jogo põe a chamada logo abaixo.
                ao_mudar.ok_or(())?(Aviso::Altura);
            }
            "pronto" => {
                self.com(vez, |a| a.pronto = true);
            }
            "volume" => {
                let volume = corpo.as_u64().ok_or(())?.min(100) as u8;
                dados::guardar(&dados::Lembrado { volume_da_musica: volume, ..dados::ler() }).map_err(drop)?;
            }
            "escreve" => self.teclado(app, vez, corpo == &json!(true)),
            "sala" => self.sala(app, vez, corpo == &json!(true)),
            "musica" => return rede::do_video(corpo.as_str().ok_or(())?),
            "buscar" | "agir" => {
                let passe = self.com(vez, |a| a.passe.clone()).ok_or(())?;
                let texto = corpo.as_str().ok_or(())?;
                return if oque == "agir" { rede::agir(&passe, texto) } else { rede::buscar(&passe, texto) };
            }
            _ => return Err(()),
        }
        self.acordar(vez);
        Ok(Value::Null)
    }

    fn acordar(&self, vez: u64) {
        if let Some(quem) = self.com(vez, |a| a.seguidor) {
            // SAFETY: se ele ainda não escuta, a mensagem se perde, e ele olha de novo sozinho.
            unsafe { PostThreadMessageW(quem, WM_APP, 0, 0) };
        }
    }

    /// O teclado é do jogo. A janela só o pega enquanto a pessoa escreve na busca.
    fn teclado(&self, app: &AppHandle, vez: u64, meu: bool) {
        let mudou = self.com(vez, |a| (std::mem::replace(&mut a.escrevendo, meu) != meu).then_some(a.jogo)).flatten();
        let (Some(jogo), Some(janela)) = (mudou, app.get_webview_window(&nome(vez))) else { return };
        let _ = janela.set_focusable(meu);
        if meu {
            let _ = janela.set_focus();
            let _ = janela.as_ref().set_focus();
        } else {
            // SAFETY: uma janela que já fechou é só um número que o sistema recusa.
            unsafe { SetForegroundWindow(jogo as HWND) };
        }
    }

    fn sala(&self, app: &AppHandle, vez: u64, sim: bool) {
        let Some((escuta, passe, ao_mudar)) = self.com(vez, |a| {
            a.escuta += 1;
            a.na_sala = sim;
            (a.escuta, a.passe.clone(), Arc::clone(&a.ao_mudar))
        }) else {
            return;
        };
        // É daqui que acende o neon de quem está ouvindo.
        ao_mudar(Aviso::Tocando(sim));
        if !sim {
            return rede::sair(&passe);
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let vale = || app.state::<Self>().com(vez, |a| a.escuta == escuta).unwrap_or(false);
            rede::ouvir(&site::endereco(), &passe, vale, |aviso| {
                // Lido e escrito de novo: só dados entram na página, nunca outra coisa.
                let dados = aviso.and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
                if let Some(janela) = app.get_webview_window(&nome(vez)) {
                    let _ = janela.eval(format!("daSala({dados})"));
                }
            });
        });
    }
}

fn montar(app: &AppHandle, vez: u64) -> tauri::Result<WebviewWindow> {
    let onde = WebviewUrl::CustomProtocol(Url::parse("tocador://localhost/").map_err(tauri::Error::InvalidUrl)?);
    WebviewWindowBuilder::new(app, nome(vez), onde)
        .title("Ouvir junto")
        .inner_size(10.0, 10.0)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .focusable(false)
        .incognito(true) // sem cookies do YouTube de uma vez para a outra
        .additional_browser_args(NAVEGADOR)
        .on_navigation(|u| u.host_str() == Some("tocador.localhost") || u.scheme() == PAGINA)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
}

/// Entrega a página e atende o que ela pede, fora da linha que cuida das janelas.
pub fn atender(contexto: UriSchemeContext<'_, Wry>, pedido: Request<Vec<u8>>, resposta: UriSchemeResponder) {
    let (app, janela) = (contexto.app_handle().clone(), contexto.webview_label().to_owned());
    std::thread::spawn(move || resposta.respond(responder(&app, &janela, &pedido)));
}

fn responder(app: &AppHandle, janela: &str, pedido: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let com = |status: StatusCode, tipo: &str, corpo: Vec<u8>| {
        let pronta = Response::builder().status(status).header(header::CONTENT_TYPE, tipo).header(header::CACHE_CONTROL, "no-store");
        pronta.header(header::CONTENT_SECURITY_POLICY, REGRAS).body(Cow::Owned(corpo)).unwrap_or_default()
    };
    let oque = pedido.uri().path().trim_start_matches('/');
    if pedido.method() == Method::GET && oque.is_empty() {
        let antes = format!("<script>{HOSPEDE} window.volumeGuardado = {};</script><script>", dados::ler().volume_da_musica);
        return com(StatusCode::OK, "text/html; charset=utf-8", TEXTO.replacen("<script>", &antes, 1).into_bytes());
    }
    // O player do YouTube mora dentro desta página, e não pode pedir nada.
    let nosso = pedido.headers().get(header::ORIGIN).is_some_and(|o| o == ORIGEM);
    let vez = janela.strip_prefix("tocador-").and_then(|v| v.parse().ok()).filter(|_| nosso && pedido.method() == Method::POST);
    let corpo = serde_json::from_slice(pedido.body()).ok();
    match vez.zip(corpo).ok_or(()).and_then(|(vez, corpo)| app.state::<Tocador>().pedir(app, vez, oque, &corpo)) {
        Ok(dito) => com(StatusCode::OK, "application/json", dito.to_string().into_bytes()),
        Err(()) => com(StatusCode::BAD_GATEWAY, "application/json", b"null".to_vec()),
    }
}

thread_local! {
    /// Uma mensagem por vez, mesmo com a janela do jogo andando.
    static AVISADO: Cell<bool> = const { Cell::new(false) };
}

/// O sistema chama aqui, nesta mesma linha, quando uma janela muda. Só acorda: quem mexe é o `acertar`.
unsafe extern "system" fn mudou(_: HWINEVENTHOOK, _: u32, _: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == OBJID_WINDOW && !AVISADO.replace(true) {
        // SAFETY: manda para a própria linha.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) };
    }
}

struct Gancho(HWINEVENTHOOK);

impl Gancho {
    /// `de`: só o que acontece neste processo; zero é qualquer um.
    fn novo(primeiro: u32, ultimo: u32, de: u32) -> Self {
        // SAFETY: a função existe enquanto o programa existir, e quem pôs o gancho o tira.
        Self(unsafe { SetWinEventHook(primeiro, ultimo, null_mut(), Some(mudou), de, 0, WINEVENT_OUTOFCONTEXT) })
    }
}

impl Drop for Gancho {
    fn drop(&mut self) {
        // SAFETY: é nosso, e sai na mesma linha em que entrou.
        unsafe { UnhookWinEvent(self.0) };
    }
}

struct Procura {
    pid: u32,
    achada: HWND,
    area: i64,
}

unsafe extern "system" fn uma_janela(janela: HWND, procura: LPARAM) -> i32 {
    // SAFETY: `procura` é o endereço que `maior_janela` passou, e ela espera esta função terminar.
    let p = unsafe { &mut *(procura as *mut Procura) };
    if dono(janela) == p.pid && a_vista(janela) {
        let area = tela_de(janela).map_or(0, |(_, _, l, a)| i64::from(l) * i64::from(a));
        if area > p.area {
            (p.achada, p.area) = (janela, area);
        }
    }
    1
}

fn dono(janela: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: uma janela que já fechou só deixa o zero.
    unsafe { GetWindowThreadProcessId(janela, &raw mut pid) };
    pid
}

/// Minimizada, ela continua "visível" para o Windows.
fn a_vista(janela: HWND) -> bool {
    // SAFETY: as três só perguntam, e respondem não para uma janela que já fechou.
    unsafe { IsWindow(janela) != 0 && IsWindowVisible(janela) != 0 && IsIconic(janela) == 0 }
}

fn maior_janela(pid: u32) -> HWND {
    let mut p = Procura { pid, achada: null_mut(), area: 0 };
    // SAFETY: `p` vive até a volta, e só `uma_janela` o usa.
    unsafe { EnumWindows(Some(uma_janela), &raw mut p as LPARAM) };
    p.achada
}

/// Onde está o desenho do jogo, sem a barra de título: esquerda, topo, largura e altura, em pontos da tela.
fn tela_de(janela: HWND) -> Option<(i32, i32, i32, i32)> {
    let (mut r, mut canto) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, POINT { x: 0, y: 0 });
    // SAFETY: as duas estruturas são nossas e vivem até a volta.
    let certo = unsafe { GetClientRect(janela, &raw mut r) != 0 && ClientToScreen(janela, &raw mut canto) != 0 };
    certo.then_some((canto.x, canto.y, r.right, r.bottom))
}

fn acima_de_todas(janela: HWND) -> bool {
    // SAFETY: só pergunta.
    unsafe { GetWindowLongPtrW(janela, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

/// O que a página pediu, lido de uma vez.
struct Vontade {
    pronto: bool,
    escrevendo: bool,
    quadro: Tamanho,
    encolhendo: bool,
}

struct Seguidor<'a> {
    tocador: &'a Tocador,
    janela: &'a WebviewWindow,
    vez: u64,
    nossa: HWND,
    jogo: HWND,
    pid: u32,
    ganchos: Vec<Gancho>,
    onde: (i32, i32, i32, i32),
    visivel: bool,
    pausado: bool,
    sumiu: Option<Instant>,
}

impl Seguidor<'_> {
    /// `None`: o tocador fechou.
    fn vontade(&self) -> Option<Vontade> {
        let (eu, jogo) = (unsafe { GetCurrentThreadId() }, self.jogo as isize);
        self.tocador.com(self.vez, |a| {
            (a.seguidor, a.jogo) = (eu, jogo);
            if a.quadro != a.tamanho && a.mudou_em.elapsed() >= ENCOLHE_EM {
                a.quadro = a.tamanho;
            }
            Vontade { pronto: a.pronto, escrevendo: a.escrevendo, quadro: a.quadro, encolhendo: a.quadro != a.tamanho }
        })
    }

    fn achar_o_jogo(&mut self) -> bool {
        if a_vista(self.jogo) {
            return true;
        }
        // Minimizado é o mesmo jogo: só se procura outro quando este fechou.
        if unsafe { IsWindow(self.jogo) } == 0 {
            let pid = processo::procurar().unwrap_or(0);
            self.jogo = if pid == 0 { null_mut() } else { maior_janela(pid) };
            if pid != self.pid {
                self.pid = pid;
                self.ganchos.clear();
                if pid != 0 {
                    self.ganchos.push(Gancho::novo(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, pid));
                    self.ganchos.push(Gancho::novo(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, pid));
                }
            }
        }
        a_vista(self.jogo)
    }

    fn pausar(&mut self, sim: bool) {
        if self.pausado != sim {
            self.pausado = sim;
            let _ = self.janela.eval(format!("esconder({sim})"));
        }
    }

    /// Põe a janela onde ela deve estar agora. Devolve de quanto em quanto tempo olhar de novo.
    fn acertar(&mut self) -> Option<u32> {
        let quer = self.vontade()?;
        let tela = if self.achar_o_jogo() { tela_de(self.jogo) } else { None };
        let Some((x, y, _, _)) = tela.filter(|_| quer.pronto) else {
            if std::mem::take(&mut self.visivel) {
                let _ = self.janela.hide();
            }
            if quer.pronto && self.sumiu.get_or_insert_with(Instant::now).elapsed() > PAUSA_EM {
                self.pausar(true);
            }
            return Some(CALMO);
        };
        self.sumiu = None;
        self.pausar(false);
        let escala = f64::from(unsafe { GetDpiForWindow(self.jogo) }.max(1)) / DPI_NORMAL;
        let pontos = |v: f64| (v * escala).round() as i32;
        let onde = (x + pontos(VAO), y + pontos(VAO), pontos(quer.quadro.0), pontos(quer.quadro.1));
        self.empilhar(onde, quer.escrevendo);
        if !std::mem::replace(&mut self.visivel, true) {
            let _ = self.janela.show();
        }
        Some(if quer.encolhendo { COM_PRESSA } else { CALMO })
    }

    /// Com o jogo na frente, fica acima dele: clicar no quarto não o cobre. Com outro programa na frente, desce para logo
    /// acima do jogo, e o que cobre o jogo cobre o tocador também. A música continua.
    fn empilhar(&mut self, onde: (i32, i32, i32, i32), escrevendo: bool) {
        // SAFETY: todas perguntam ou mexem só na nossa janela, e uma janela que já fechou é recusada.
        unsafe {
            let na_frente = GetForegroundWindow();
            // Um clique nosso levou o teclado do jogo sem precisar: devolve.
            if na_frente == self.nossa && !escrevendo {
                SetForegroundWindow(self.jogo);
            }
            let com_o_jogo = na_frente == self.nossa || dono(na_frente) == self.pid;
            let vizinha = GetWindow(self.jogo, GW_HWNDPREV);
            let (no_alto, junto) = (acima_de_todas(self.nossa), vizinha == self.nossa);
            let depois_de = match (com_o_jogo, no_alto) {
                (true, true) => None,
                (true, false) => Some(HWND_TOPMOST),
                (false, false) if junto => None,
                (false, _) if junto || vizinha.is_null() || acima_de_todas(vizinha) => Some(HWND_NOTOPMOST),
                (false, _) => Some(vizinha),
            };
            if depois_de.is_none() && onde == self.onde {
                return;
            }
            let mut como = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER;
            if depois_de.is_none() {
                como |= SWP_NOZORDER;
            }
            if onde == self.onde {
                como |= SWP_NOMOVE | SWP_NOSIZE;
            }
            self.onde = onde;
            SetWindowPos(self.nossa, depois_de.unwrap_or(null_mut()), onde.0, onde.1, onde.2, onde.3, como);
        }
    }
}

/// Vive enquanto o tocador estiver aberto. Parado, só acorda 4 vezes por segundo.
fn seguir(app: &AppHandle, janela: &WebviewWindow, vez: u64) {
    let Ok(nossa) = janela.hwnd() else { return };
    let tocador = app.state::<Tocador>();
    let mut s = Seguidor {
        tocador: &tocador,
        janela,
        vez,
        nossa: nossa.0,
        jogo: null_mut(),
        pid: 0,
        ganchos: Vec::new(),
        onde: (0, 0, 0, 0),
        visivel: false,
        pausado: false,
        sumiu: None,
    };
    let _na_frente = Gancho::novo(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0);
    let mut ritmo = CALMO;
    // SAFETY: relógio e mensagens são desta linha, e a estrutura vive enquanto a espera durar.
    unsafe {
        let relogio = SetTimer(null_mut(), 0, ritmo, None);
        let mut mensagem: MSG = std::mem::zeroed();
        while let Some(novo) = s.acertar() {
            if novo != ritmo {
                ritmo = novo;
                SetTimer(null_mut(), relogio, ritmo, None);
            }
            if GetMessageW(&raw mut mensagem, null_mut(), 0, 0) <= 0 {
                break;
            }
            AVISADO.set(false);
        }
        KillTimer(null_mut(), relogio);
    }
}
