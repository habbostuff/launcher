//! O G-Earth desvia o Habbo para ele pelo arquivo de endereços do computador. Com o desvio, o nosso jogo não entraria:
//! melhor avisar antes de gastar o código.

pub fn conferir() -> Result<(), String> {
    if desviado(&std::fs::read_to_string(sistema::enderecos()).unwrap_or_default()) { sistema::resolver() } else { Ok(()) }
}

fn desviado(hosts: &str) -> bool {
    hosts.lines().map(|l| l.split('#').next().unwrap_or_default().trim()).any(|l| l.starts_with("127.") && l.contains(".habbo."))
}

#[cfg(unix)]
mod sistema {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::process::Command;
    use std::time::Duration;

    /// Onde o G-Earth, se estiver aberto, escuta o jogo.
    const PORTA_DO_GEARTH: &str = "-iTCP:30000";
    const AUXILIAR_DO_GEARTH: &str = "/var/run/com.gearth.hosts-helper.sock";

    pub fn enderecos() -> &'static str {
        "/etc/hosts"
    }

    pub fn resolver() -> Result<(), String> {
        if gearth_escutando() {
            Err("O G-Earth está desviando o Habbo. Feche o G-Earth e toque em Jogar de novo.".into())
        } else if desfazer_desvio() {
            Ok(())
        } else {
            Err("O G-Earth fechou no meio e deixou o Habbo desviado neste Mac. Reinicie o Mac e tente de novo.".into())
        }
    }

    /// Pede ao auxiliar do G-Earth, o mesmo que criou o desvio, para tirá-lo.
    fn desfazer_desvio() -> bool {
        let pedir = || -> std::io::Result<String> {
            let mut c = UnixStream::connect(AUXILIAR_DO_GEARTH)?;
            c.set_read_timeout(Some(Duration::from_secs(5)))?;
            c.write_all(b"REMOVE\n")?;
            c.shutdown(std::net::Shutdown::Write)?;
            let mut r = String::new();
            c.take(1024).read_to_string(&mut r)?;
            Ok(r)
        };
        pedir().is_ok_and(|r| r.starts_with("OK"))
    }

    /// Olha a tabela de portas em vez de conectar.
    fn gearth_escutando() -> bool {
        Command::new("/usr/sbin/lsof")
            .args(["-nP", PORTA_DO_GEARTH, "-sTCP:LISTEN"])
            .output()
            .is_ok_and(|r| String::from_utf8_lossy(&r.stdout).contains("LISTEN"))
    }
}

#[cfg(windows)]
mod sistema {
    use std::path::PathBuf;

    pub fn enderecos() -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\drivers\etc\hosts")
    }

    pub fn resolver() -> Result<(), String> {
        Err("O G-Earth está desviando o Habbo neste computador. Abra e feche o G-Earth, e toque em Jogar de novo.".into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn percebe_o_desvio_do_gearth() {
        assert!(desviado("127.0.0.1 localhost\n127.0.0.2 game-br.habbo.com # G-Earth\n"));
        assert!(!desviado("127.0.0.1 localhost\n# 127.0.0.2 game-br.habbo.com\n168.1.1.1 anime.exemplo.net\n"));
    }
}
