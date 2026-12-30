//! A porta por onde o jogo chega ao launcher, só dentro deste computador.
//! No Mac é um arquivo que só este usuário abre. No Windows é uma porta interna, e o jogo diz primeiro a senha que está nesse arquivo.

pub use sistema::{Ligacao, Porteiro};

#[cfg(unix)]
mod sistema {
    use std::io::Result;
    use std::os::unix::fs::PermissionsExt;
    pub use std::os::unix::net::UnixStream as Ligacao;
    use std::path::Path;

    pub struct Porteiro(std::os::unix::net::UnixListener);

    impl Porteiro {
        pub fn abrir(lugar: &Path) -> Result<Self> {
            if let Some(pasta) = lugar.parent() {
                std::fs::create_dir_all(pasta)?;
            }
            let _ = std::fs::remove_file(lugar);
            let porteiro = std::os::unix::net::UnixListener::bind(lugar)?;
            std::fs::set_permissions(lugar, std::fs::Permissions::from_mode(0o600))?;
            Ok(Self(porteiro))
        }

        /// Espera alguém chegar. `None`: não era o jogo.
        pub fn proxima(&self) -> Option<Ligacao> {
            self.0.accept().ok().map(|(ligacao, _)| ligacao)
        }
    }

    #[cfg(test)]
    pub fn bater(lugar: &Path) -> Result<Ligacao> {
        Ligacao::connect(lugar)
    }
}

#[cfg(windows)]
mod sistema {
    use std::fmt::Write as _;
    use std::io::{Error, Read, Result};
    use std::net::{Ipv4Addr, TcpListener};
    pub use std::net::TcpStream as Ligacao;
    use std::path::Path;
    use std::time::Duration;

    use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

    use crate::dados;

    const PACIENCIA: Duration = Duration::from_secs(2);

    pub struct Porteiro {
        ouvinte: TcpListener,
        senha: String,
    }

    fn sortear() -> Result<String> {
        let mut bytes = [0u8; 16];
        // SAFETY: o tamanho passado é o do vetor.
        let certo = unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), bytes.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        if certo != 0 {
            return Err(Error::other("sem números sorteados"));
        }
        Ok(bytes.iter().fold(String::new(), |mut texto, b| {
            let _ = write!(texto, "{b:02x}");
            texto
        }))
    }

    impl Porteiro {
        /// A porta e a senha mudam a cada vez. A pasta é só deste usuário do Windows.
        pub fn abrir(lugar: &Path) -> Result<Self> {
            let ouvinte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let senha = sortear()?;
            let bilhete = format!("{} {senha}", ouvinte.local_addr()?.port());
            dados::gravar_so_meu(lugar, bilhete.as_bytes()).map_err(Error::other)?;
            Ok(Self { ouvinte, senha })
        }

        /// Espera alguém chegar. `None`: não era o jogo.
        pub fn proxima(&self) -> Option<Ligacao> {
            let (ligacao, _) = self.ouvinte.accept().ok()?;
            self.sabe_a_senha(&ligacao).ok()?.then_some(ligacao)
        }

        /// Lê letra por letra: o que vem depois da senha já é do canal.
        fn sabe_a_senha(&self, mut ligacao: &Ligacao) -> Result<bool> {
            ligacao.set_nodelay(true)?;
            ligacao.set_read_timeout(Some(PACIENCIA))?;
            let mut dita = vec![0; self.senha.len() + 1];
            ligacao.read_exact(&mut dita)?;
            ligacao.set_read_timeout(None)?;
            Ok(dita.strip_suffix(b"\n") == Some(self.senha.as_bytes()))
        }
    }

    #[cfg(test)]
    pub fn bater(lugar: &Path) -> Result<Ligacao> {
        use std::io::Write as _;
        let bilhete = std::fs::read_to_string(lugar)?;
        let (porta, senha) = bilhete.split_once(' ').ok_or_else(|| Error::other("bilhete estranho"))?;
        let mut ligacao = Ligacao::connect((Ipv4Addr::LOCALHOST, porta.parse().map_err(Error::other)?))?;
        ligacao.write_all(format!("{senha}\n").as_bytes())?;
        Ok(ligacao)
    }
}

/// As duas pontas de uma ligação de verdade: a do jogo e a nossa.
#[cfg(test)]
pub fn par() -> (Ligacao, Ligacao) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let lugar = std::env::temp_dir().join(format!("habbostuff-porta-{}-{}", std::process::id(), VEZ.fetch_add(1, Ordering::Relaxed)));
    let porteiro = Porteiro::abrir(&lugar).expect("porta");
    let jogo = sistema::bater(&lugar).expect("bateu");
    let nossa = porteiro.proxima().expect("entrou");
    std::fs::remove_file(lugar).expect("apagou");
    (jogo, nossa)
}

#[cfg(test)]
mod testes {
    use std::io::{BufRead, BufReader, Write};

    use super::*;

    #[test]
    fn o_que_um_escreve_o_outro_le_inteiro() {
        let (mut jogo, mut nossa) = par();
        writeln!(jogo, "primeira").expect("escreveu");
        writeln!(nossa, "resposta").expect("escreveu");
        let ler = |de: &Ligacao| {
            let mut linha = String::new();
            BufReader::new(de).read_line(&mut linha).expect("leu");
            linha
        };
        assert_eq!((ler(&nossa).as_str(), ler(&jogo).as_str()), ("primeira\n", "resposta\n"));
    }

    #[cfg(windows)]
    #[test]
    fn sem_a_senha_ninguem_entra() {
        let lugar = std::env::temp_dir().join(format!("habbostuff-senha-{}", std::process::id()));
        let porteiro = Porteiro::abrir(&lugar).expect("porta");
        let bilhete = std::fs::read_to_string(&lugar).expect("bilhete");
        std::fs::remove_file(lugar).expect("apagou");
        let (porta, senha) = bilhete.split_once(' ').expect("porta e senha");
        assert_eq!(senha.len(), 32);
        let mut intruso = Ligacao::connect(("127.0.0.1", porta.parse().expect("número"))).expect("chegou");
        writeln!(intruso, "{}", "0".repeat(32)).expect("tentou");
        assert!(porteiro.proxima().is_none());
    }
}
