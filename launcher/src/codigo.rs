//! O código de login que a pessoa copia no site do Habbo. Nunca é mostrado, gravado nem registrado.

const TAMANHO: std::ops::RangeInclusive<usize> = 36..=60;
const VERSAO: &str = ".V4";
const SERVIDORES: [&str; 1] = ["hhbr"];

pub struct Codigo {
    pub servidor: &'static str,
    pub ticket: String,
}

impl std::fmt::Debug for Codigo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Codigo({}, escondido)", self.servidor)
    }
}

/// Aceita `hhbr.<código>.V4` e o link `habbo://…?server=hhbr&token=<código>.V4`, com ou sem sufixo.
pub fn ler(texto: &str) -> Option<Codigo> {
    let texto = texto.trim();
    if texto.contains(char::is_whitespace) {
        return None;
    }
    let (resto, separador) = match texto.strip_prefix("habbo://") {
        Some(link) => (link.split_once("?server=")?.1, "&token="),
        None => (texto, "."),
    };
    let (servidor, resto) = SERVIDORES.iter().find_map(|s| Some((*s, resto.strip_prefix(s)?.strip_prefix(separador)?)))?;
    let (corpo, sufixo) = resto.split_once(VERSAO)?;
    let limpo = TAMANHO.contains(&corpo.len()) && corpo.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    let fim = sufixo.is_empty() || (sufixo.starts_with('.') && !sufixo.contains('&'));
    (limpo && fim).then(|| Codigo { servidor, ticket: format!("{corpo}{VERSAO}") })
}

#[cfg(test)]
mod testes {
    use super::*;

    const FALSO: &str = "00000000-1111-2222-3333-444444444444-55555555";

    #[test]
    fn le_o_codigo_e_o_link_do_site() {
        for texto in [
            format!("hhbr.{FALSO}.V4"),
            format!("  hhbr.{FALSO}.V4.abc \n"),
            format!("habbo://hab?server=hhbr&token={FALSO}.V4"),
            format!("habbo://hab?server=hhbr&token={FALSO}.V4.x9"),
        ] {
            let lido = ler(&texto).expect("devia ler");
            assert_eq!((lido.servidor, lido.ticket.as_str()), ("hhbr", format!("{FALSO}.V4").as_str()));
        }
    }

    #[test]
    fn recusa_o_que_nao_e_codigo() {
        for texto in [
            String::new(),
            "minha senha 123".into(),
            format!("hhus.{FALSO}.V4"),
            format!("hhbr.{FALSO}.V3"),
            format!("hhbr&token={FALSO}.V4"),
            format!("habbo://hab?server=hhbr.{FALSO}.V4"),
            format!("hhbr.{FALSO}.V4 -outra"),
            format!("hhbr.{FALSO}.V4&x=1"),
            format!("hhbr.{FALSO};rm.V4"),
            "hhbr.123.V4".into(),
            format!("hhbr.{FALSO}{FALSO}.V4"),
        ] {
            assert!(ler(&texto).is_none(), "não devia ler {texto:?}");
        }
    }

    #[test]
    fn nunca_aparece_ao_ser_impresso() {
        let lido = ler(&format!("hhbr.{FALSO}.V4")).expect("devia ler");
        assert!(!format!("{lido:?}").contains("4444"));
    }
}
