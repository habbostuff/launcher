//! O botão Jogar: espera o código do site, abre o nosso cliente em Rust e acompanha o peso dele.

use std::io::Write;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::codigo::{self, Codigo};
use crate::processo::{self, Medida};
use crate::{area, dados, desvio, rust};

const PAGINA_DO_CODIGO: &str = "https://www.habbo.com.br/settings/avatars";
const PRAZO_DO_CODIGO: Duration = Duration::from_secs(15 * 60);
const OLHAR_A_COPIA: Duration = Duration::from_millis(400);
const OLHAR_O_JOGO: Duration = Duration::from_secs(3);
const ANOTAR_A_CADA: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "fase", rename_all = "snake_case")]
pub enum Fase {
    Parado { aviso: Option<String> },
    Preparando,
    Esperando,
    Abrindo,
    Aberto { desde: u64, mb: u64 },
}

#[derive(Default)]
struct Guardado {
    fase: Option<Fase>,
    colado: Option<Codigo>,
    filho: Option<Child>,
}

#[derive(Default)]
pub struct Jogo {
    guardado: Mutex<Guardado>,
    /// Cada toque em Jogar ou Cancelar muda o número; o roteiro antigo percebe e para.
    vez: AtomicU64,
}

impl Jogo {
    fn abrir(&self) -> MutexGuard<'_, Guardado> {
        self.guardado.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn fase(&self) -> Fase {
        self.abrir().fase.clone().unwrap_or(Fase::Parado { aviso: None })
    }

    fn mudar(&self, app: &AppHandle, nova: Fase) {
        let mut g = self.abrir();
        if g.fase.as_ref() == Some(&nova) {
            return;
        }
        g.fase = Some(nova.clone());
        drop(g);
        let _ = app.emit("jogo", nova);
    }

    /// Muda só se este roteiro ainda for o da vez.
    fn mudar_se(&self, app: &AppHandle, vez: u64, nova: Fase) -> bool {
        let vale = self.vez.load(Ordering::SeqCst) == vez;
        if vale {
            self.mudar(app, nova);
        }
        vale
    }

    pub fn jogar(&self, app: &AppHandle) {
        if !matches!(self.fase(), Fase::Parado { .. }) {
            return;
        }
        let vez = self.vez.fetch_add(1, Ordering::SeqCst) + 1;
        self.abrir().colado = None;
        self.mudar(app, Fase::Preparando);
        let app = app.clone();
        std::thread::spawn(move || {
            let jogo = app.state::<Jogo>();
            if let Err(aviso) = jogo.roteiro(&app, vez) {
                jogo.mudar_se(&app, vez, Fase::Parado { aviso: Some(aviso) });
            }
        });
    }

    pub fn cancelar(&self, app: &AppHandle) {
        if matches!(self.fase(), Fase::Preparando | Fase::Esperando) {
            self.vez.fetch_add(1, Ordering::SeqCst);
            self.mudar(app, Fase::Parado { aviso: None });
        }
    }

    /// O código colado à mão na tela. `false`: não é um código do Habbo.
    pub fn colar(&self, texto: &str) -> bool {
        let lido = codigo::ler(texto);
        let certo = lido.is_some();
        if certo {
            self.abrir().colado = lido;
        }
        certo
    }

    /// Termina quando o jogo abre ou quando a pessoa cancela no caminho.
    fn roteiro(&self, app: &AppHandle, vez: u64) -> Result<(), String> {
        let instalado = rust::achar()?;
        desvio::conferir()?;
        // O contador vem antes de abrir o site: só o que for copiado daqui em diante conta.
        let mut visto = area::contador();
        if !self.mudar_se(app, vez, Fase::Esperando) {
            return Ok(());
        }
        processo::abrir_no_navegador(PAGINA_DO_CODIGO)?;
        let fim = Instant::now() + PRAZO_DO_CODIGO;
        let achado = loop {
            if self.vez.load(Ordering::SeqCst) != vez {
                return Ok(());
            }
            if let Some(colado) = self.abrir().colado.take() {
                break colado;
            }
            let agora = area::contador();
            if agora != visto {
                visto = agora;
                if let Some(copiado) = area::ler().as_deref().and_then(codigo::ler) {
                    if area::contador() == visto {
                        area::limpar();
                    }
                    break copiado;
                }
            }
            if Instant::now() > fim {
                return Err("O tempo acabou sem o código. Toque em Jogar para tentar de novo.".into());
            }
            std::thread::sleep(OLHAR_A_COPIA);
        };
        desvio::conferir()?;
        if self.mudar_se(app, vez, Fase::Abrindo) {
            let filho = lancar(&instalado, &achado)?;
            self.abrir().filho = Some(filho);
        }
        Ok(())
    }

    /// Roda enquanto o launcher estiver aberto: vê o jogo abrir e fechar, também o que já estava aberto antes dele.
    pub fn acompanhar(app: &AppHandle) {
        let app = app.clone();
        std::thread::spawn(move || {
            let jogo = app.state::<Jogo>();
            let mut anotado = None::<Instant>;
            let mut abrindo_desde = None::<Instant>;
            loop {
                let (pid, saida) = jogo.olhar();
                match pid.and_then(processo::medir) {
                    Some(m) => {
                        jogo.vez.fetch_add(1, Ordering::SeqCst); // já há um jogo aberto: ninguém mais espera o código
                        jogo.mudar(&app, Fase::Aberto { desde: m.desde, mb: m.mb });
                        if anotado.is_none_or(|a| a.elapsed() >= ANOTAR_A_CADA) {
                            anotado = Some(Instant::now());
                            let _ = anotar(&m);
                        }
                    }
                    None if matches!(jogo.fase(), Fase::Aberto { .. }) || (saida.is_some() && jogo.fase() == Fase::Abrindo) => {
                        jogo.mudar(&app, Fase::Parado { aviso: saida.and_then(processo::explicar_saida) });
                    }
                    None => {}
                }
                // Abriu e sumiu sem deixar rastro: não deixa a tela presa em "Abrindo".
                abrindo_desde = if jogo.fase() == Fase::Abrindo { abrindo_desde.or_else(|| Some(Instant::now())) } else { None };
                if abrindo_desde.is_some_and(|a| a.elapsed() > Duration::from_secs(20)) {
                    jogo.mudar(&app, Fase::Parado { aviso: Some("O Habbo não abriu. Toque em Jogar para tentar de novo.".into()) });
                }
                std::thread::sleep(OLHAR_O_JOGO);
            }
        });
    }

    /// Fecha o jogo daqui. Ele não tem nada por salvar: o hotel guarda tudo.
    pub fn encerrar(&self) {
        let nosso = self.abrir().filho.as_ref().map(Child::id);
        if let Some(pid) = nosso.or_else(processo::procurar) {
            processo::encerrar(pid);
        }
    }

    /// O processo do jogo, se houver, e como terminou o que nós abrimos.
    fn olhar(&self) -> (Option<u32>, Option<ExitStatus>) {
        let mut g = self.abrir();
        let saida = g.filho.as_mut().and_then(|f| f.try_wait().ok().flatten());
        if saida.is_some() {
            g.filho = None;
        }
        let nosso = g.filho.as_ref().map(Child::id);
        drop(g);
        (nosso.or_else(processo::procurar), saida)
    }
}

fn lancar(instalado: &rust::Instalado, codigo: &Codigo) -> Result<Child, String> {
    let mut filho = instalado
        .comando()
        .stdout(Stdio::null())
        .stderr(rust::preparar_pasta())
        .spawn()
        .map_err(|e| format!("O Habbo não abriu: {e}"))?;
    if let Some(entrada) = filho.stdin.take() {
        rust::Instalado::entregar(entrada, codigo).map_err(|e| format!("O jogo abriu e fechou em seguida: {e}"))?;
    }
    Ok(filho)
}

/// Só números, uma linha por minuto: é o que mostra se o jogo começa a pesar com o tempo.
fn anotar(m: &Medida) -> std::io::Result<()> {
    let arquivo = dados::pasta().join("medicao-rust.csv");
    let novo = !arquivo.exists();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(arquivo)?;
    if novo {
        writeln!(f, "quando,minutos_aberto,mb,cpu_s")?;
    }
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    writeln!(f, "{agora},{},{},{}", agora.saturating_sub(m.desde) / 60, m.mb, m.cpu_s)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn codigo_colado_so_vale_se_for_do_habbo() {
        let jogo = Jogo::default();
        assert!(!jogo.colar("oi"));
        assert!(jogo.colar("hhbr.00000000-1111-2222-3333-444444444444-55555555.V4"));
        assert_eq!(jogo.fase(), Fase::Parado { aviso: None });
    }
}
