//! Onde o launcher guarda as coisas dele, e o pouco que ele lembra: o seu nick.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const MAXIMO_NICK: usize = 40;

/// A mesma pasta que as outras ferramentas já usam.
#[cfg(target_os = "macos")]
pub fn pasta() -> PathBuf {
    std::env::home_dir().unwrap_or_default().join("Library/Application Support/HabboStuff")
}

/// Longe da pasta do programa, que o instalador troca inteira a cada versão. É a que ele oferece apagar ao desinstalar.
#[cfg(windows)]
pub fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("br.habbostuff.launcher")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lembrado {
    pub nick: Option<String>,
    /// Mostrar quem está no quarto.
    pub ler_quarto: bool,
    /// De 0 a 100.
    pub volume_da_chamada: u8,
    /// De 0 a 100. No Mac, quem o guarda é o próprio tocador.
    pub volume_da_musica: u8,
}

impl Default for Lembrado {
    fn default() -> Self {
        Self { nick: None, ler_quarto: true, volume_da_chamada: 80, volume_da_musica: 40 }
    }
}

fn arquivo() -> PathBuf {
    pasta().join("launcher.json")
}

pub fn ler() -> Lembrado {
    fs::read(arquivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn guardar(l: &Lembrado) -> Result<(), String> {
    gravar_inteiro(&arquivo(), &serde_json::to_vec_pretty(l).map_err(|e| e.to_string())?)
}

/// Escreve ao lado e troca: o arquivo nunca fica pela metade.
pub fn gravar_inteiro(destino: &std::path::Path, conteudo: &[u8]) -> Result<(), String> {
    gravar(destino, conteudo, 0o644)
}

/// O mesmo, num arquivo que nenhum outro usuário do computador lê. No Windows, a pasta já é só deste usuário.
pub fn gravar_so_meu(destino: &std::path::Path, conteudo: &[u8]) -> Result<(), String> {
    gravar(destino, conteudo, 0o600)
}

#[cfg_attr(windows, expect(unused_variables))]
fn gravar(destino: &std::path::Path, conteudo: &[u8], modo: u32) -> Result<(), String> {
    use std::io::Write;
    let feito = || -> std::io::Result<()> {
        if let Some(pai) = destino.parent() {
            fs::create_dir_all(pai)?;
        }
        let novo = destino.with_extension("novo");
        let _ = fs::remove_file(&novo);
        let mut como = fs::OpenOptions::new();
        como.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut como, modo);
        como.open(&novo)?.write_all(conteudo)?;
        fs::rename(novo, destino)
    };
    feito().map_err(|e| format!("não consegui gravar: {e}"))
}

/// O nick é usado como foi escrito: ponto, vírgula e traço fazem parte dele.
pub fn limpar_nick(bruto: &str) -> Option<String> {
    let nick = bruto.trim();
    let certo = !nick.is_empty() && nick.chars().count() <= MAXIMO_NICK && !nick.chars().any(char::is_control);
    certo.then(|| nick.to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nick_fica_como_foi_escrito() {
        assert_eq!(limpar_nick("  ,Lua ").as_deref(), Some(",Lua"));
        assert_eq!(limpar_nick("-=:Ação.!?"), Some("-=:Ação.!?".into()));
        for ruim in ["", "   ", "a\nb", &"x".repeat(41)] {
            assert_eq!(limpar_nick(ruim), None);
        }
    }

    #[test]
    fn arquivo_velho_ou_estragado_nao_derruba() {
        assert_eq!(serde_json::from_str::<Lembrado>("{}").expect("lê"), Lembrado::default());
        // As opções que já saíram (o Habbo oficial e esconder o próprio neon) são ignoradas, não importa como ficaram.
        let antigo = serde_json::from_str::<Lembrado>(r#"{"nick":"Lua","oficial":true,"neon":false}"#).expect("lê");
        assert_eq!(antigo, Lembrado { nick: Some("Lua".into()), ..Lembrado::default() });
    }
}
