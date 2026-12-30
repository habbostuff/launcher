//! O nosso cliente em Rust (fork do Rustbbo), que vem dentro do app.
//! No Mac ele roda numa caixa: sem ler nem gravar os arquivos da pessoa.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::codigo::Codigo;
use crate::dados;

/// O nome do processo. O Mac corta nomes de mais de 15 letras na busca.
#[cfg(target_os = "macos")]
pub const NOME: &str = "habbostuff-jogo";
/// O registro serve para achar defeitos. A conversa do quarto fica de fora: o cliente original a escreveria aqui.
const REGISTRO: &str = "warn,client=info,client::modules::game_chat=off,client::modules::game_messenger=off";
/// Brasil, e o código de entrada só pelo canal direto.
const PEDIDO: [&str; 3] = ["--hotel", "com.br", "--ticket-from-input"];

/// No Windows, o nome do processo é o do arquivo inteiro.
#[cfg(windows)]
pub const PROGRAMA: &str = "habbostuff-jogo.exe";

pub struct Instalado {
    programa: PathBuf,
    #[cfg(target_os = "macos")]
    caixa: PathBuf,
}

/// A pasta do jogo: imagens guardadas, opções, registro e o canal. É a única em que ele grava.
fn pasta() -> PathBuf {
    dados::pasta().join("jogo")
}

/// Por onde o jogo conta ao launcher em que quarto está. Fica na única pasta que a caixa libera para ele.
pub fn canal() -> PathBuf {
    pasta().join("canal.sock")
}

/// Os retratos prontos para a ficha do jogo.
pub fn retratos() -> PathBuf {
    pasta().join("retratos")
}

/// Deixa a pasta pronta para uma partida nova e devolve onde o jogo escreve o registro dele.
pub fn preparar_pasta() -> Stdio {
    let _ = std::fs::create_dir_all(pasta());
    File::create(pasta().join("ultimo.log")).map_or_else(|_| Stdio::null(), Stdio::from)
}

pub fn achar() -> Result<Instalado, String> {
    let app = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_owned()));
    app.as_deref().and_then(Instalado::em).ok_or_else(|| "O jogo não veio neste launcher. Instale o HabboStuff de novo.".into())
}

#[cfg(target_os = "macos")]
impl Instalado {
    /// O que o cliente precisa do ambiente da pessoa. O resto não passa.
    const HERDADOS: [&str; 5] = ["HOME", "USER", "LOGNAME", "TMPDIR", "LANG"];

    fn em(app: &Path) -> Option<Self> {
        let recursos = app.parent()?.join("Resources");
        let i = Self { programa: recursos.join("Jogo.app/Contents/MacOS").join(NOME), caixa: recursos.join("jogo.sb") };
        (i.programa.is_file() && i.caixa.is_file()).then_some(i)
    }

    fn sozinho(&self) -> Command {
        use std::os::unix::process::CommandExt;
        let casa = std::env::home_dir().unwrap_or_default();
        let mut c = Command::new("/usr/bin/sandbox-exec");
        c.arg("-D").arg(format!("CASA={}", casa.display())).arg("-f").arg(&self.caixa).arg(&self.programa);
        c.env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        c.envs(Self::HERDADOS.iter().filter_map(|n| Some((*n, std::env::var_os(n)?))));
        c.process_group(0); // fechar o launcher não fecha o jogo
        c
    }
}

#[cfg(windows)]
impl Instalado {
    fn em(app: &Path) -> Option<Self> {
        let i = Self { programa: app.join("jogo").join(PROGRAMA) };
        i.programa.is_file().then_some(i)
    }

    /// O vídeo do Windows precisa do ambiente inteiro. Fechar o launcher não fecha o jogo: aqui ninguém é dono de ninguém.
    fn sozinho(&self) -> Command {
        Command::new(&self.programa)
    }
}

impl Instalado {
    /// O código não vai aqui: a linha de comando e o ambiente ficam à vista de outros programas do computador.
    pub fn comando(&self) -> Command {
        let mut c = self.sozinho();
        c.args(PEDIDO).env("RUST_LOG", REGISTRO);
        c.env("OC_CACHE", pasta().join("cache")).env("HABBOSTUFF_CANAL", canal());
        c.current_dir(pasta()).stdin(Stdio::piped());
        c
    }

    /// Entrega o código por um canal só entre os dois, que fecha em seguida.
    pub fn entregar(entrada: impl Write, codigo: &Codigo) -> std::io::Result<()> {
        let mut entrada = entrada;
        writeln!(entrada, "{}.{}", codigo.servidor, codigo.ticket)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::codigo;

    #[test]
    fn o_codigo_so_passa_pelo_canal_direto() {
        let codigo = codigo::ler("hhbr.00000000-1111-2222-3333-444444444444-55555555.V4").expect("código");
        let instalado = Instalado {
            programa: "/x/jogo".into(),
            #[cfg(target_os = "macos")]
            caixa: "/x/jogo.sb".into(),
        };
        let c = instalado.comando();
        assert!(c.get_args().any(|a| a == "--ticket-from-input"));
        assert!(!c.get_envs().any(|(n, _)| n == "OC_TICKET"));
        assert!(c.get_envs().any(|(n, v)| n == "RUST_LOG" && v.is_some_and(|v| v.to_string_lossy().contains("game_chat=off"))));
        let mut canal = Vec::new();
        Instalado::entregar(&mut canal, &codigo).expect("entrega");
        assert_eq!(canal, b"hhbr.00000000-1111-2222-3333-444444444444-55555555.V4\n");
    }

    #[test]
    fn sem_o_programa_no_app_diz_que_falta() {
        assert!(Instalado::em(Path::new("/nao/existe")).is_none());
        #[cfg(target_os = "macos")]
        assert!(NOME.len() <= 15);
    }
}
