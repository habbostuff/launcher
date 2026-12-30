//! O tocador no Mac: um programa à parte, que vem dentro do app.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

use super::Aviso;
use crate::site::{self, Passe, em_letras_simples};

/// Por onde ele recebe a versão deste launcher, para dizê-la ao site.
const DIZER_A_VERSAO: &str = "HABBOSTUFF_LAUNCHER";
const NO_APP: &str = "Resources/Tocador.app/Contents/MacOS/habbostuff-tocador";

/// O que ele escreve, uma linha a cada mudança. Uma linha que não conhecemos é ignorada.
const TOCANDO: &str = "tocando";
const PARADO: &str = "parado";
const ALTURA: &str = "altura ";

/// Quem está aberto e o fio que o mantém vivo: soltar o fio fecha o tocador, também se o launcher cair.
type Aberto = Option<(u32, ChildStdin)>;

#[derive(Default)]
struct Estado {
    aberto: Aberto,
    altura: u32,
}

pub struct Tocador {
    programa: Option<PathBuf>,
    estado: Arc<Mutex<Estado>>,
}

impl Default for Tocador {
    fn default() -> Self {
        let programa = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join(NO_APP))).filter(|p| p.is_file());
        Self { programa, estado: Arc::default() }
    }
}

fn abrir(estado: &Mutex<Estado>) -> MutexGuard<'_, Estado> {
    estado.lock().unwrap_or_else(|e| e.into_inner())
}

impl Tocador {
    pub fn existe(&self) -> bool {
        self.programa.is_some()
    }

    pub fn aberto(&self) -> bool {
        abrir(&self.estado).aberto.is_some()
    }

    /// Quanto ele ocupa por cima do jogo; zero enquanto não aparece.
    pub fn altura(&self) -> u32 {
        let g = abrir(&self.estado);
        if g.aberto.is_some() { g.altura } else { 0 }
    }

    pub fn fechar(&self) {
        abrir(&self.estado).aberto.take();
    }

    /// `ao_fechar` é chamado quando o tocador some, por qualquer motivo. `ao_mudar`, quando a música começa ou para e quando o tamanho muda.
    /// O bilhete da conta e o avatar vão pela entrada do programa: na linha de comando, os outros programas do computador o leriam.
    pub fn alternar(&self, passe: &Passe, ao_fechar: impl FnOnce() + Send + 'static, ao_mudar: impl Fn(Aviso) + Send + 'static) {
        let mut g = abrir(&self.estado);
        if g.aberto.take().is_some() {
            return;
        }
        let Some(programa) = &self.programa else { return };
        let Ok(mut filho) = Command::new(programa)
            .env(site::OUTRO_ENDERECO, site::endereco())
            .env(DIZER_A_VERSAO, site::VERSAO)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let eu = filho.id();
        let fio = filho.stdin.take().map(|mut fio| {
            // Se ele já caiu, o fim da leitura, logo abaixo, avisa.
            let _ = writeln!(fio, "{}\n{}", passe.bilhete, passe.avatar.as_deref().map(em_letras_simples).unwrap_or_default());
            (eu, fio)
        });
        *g = Estado { aberto: fio, altura: 0 };
        drop(g);
        let guardado = Arc::clone(&self.estado);
        std::thread::spawn(move || {
            // O fim da leitura é o tocador terminando.
            for linha in filho.stdout.take().into_iter().flat_map(|s| BufReader::new(s).lines().map_while(Result::ok)) {
                match (linha.as_str(), linha.strip_prefix(ALTURA).and_then(|n| n.parse().ok())) {
                    (TOCANDO, _) => ao_mudar(Aviso::Tocando(true)),
                    (PARADO, _) => ao_mudar(Aviso::Tocando(false)),
                    (_, Some(altura)) => {
                        let mut g = abrir(&guardado);
                        // Fechou e abriu de novo depressa: a altura do antigo não vale para o novo.
                        if g.aberto.as_ref().is_some_and(|(quem, _)| *quem == eu) {
                            g.altura = altura;
                            drop(g);
                            ao_mudar(Aviso::Altura);
                        }
                    }
                    _ => {}
                }
            }
            ao_mudar(Aviso::Tocando(false));
            let _ = filho.wait();
            abrir(&guardado).aberto.take_if(|(quem, _)| *quem == eu);
            ao_fechar();
        });
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    /// O `cat` se comporta como o tocador: vive até o fio ser solto.
    fn com(programa: &str) -> Tocador {
        Tocador { programa: Some(programa.into()), estado: Arc::default() }
    }

    fn de(bilhete: &str) -> Passe {
        Passe { bilhete: bilhete.into(), avatar: Some("Lua".into()) }
    }

    #[test]
    fn o_botao_abre_e_fecha_e_o_programa_termina() {
        let (tocador, (manda, recebe)) = (com("/bin/cat"), channel());
        for _ in 0..2 {
            let manda = manda.clone();
            tocador.alternar(
                &de("b"),
                move || {
                    let _ = manda.send(());
                },
                drop,
            );
            assert!(tocador.aberto());
            tocador.alternar(&de("b"), || panic!("fechar não abre outro"), drop);
            assert!(!tocador.aberto());
            recebe.recv_timeout(Duration::from_secs(5)).expect("terminou");
        }
    }

    #[test]
    fn se_ele_cair_o_launcher_fica_sabendo() {
        let (tocador, (manda, recebe)) = (com("/usr/bin/true"), channel());
        tocador.alternar(
            &de("b"),
            move || {
                let _ = manda.send(());
            },
            drop,
        );
        recebe.recv_timeout(Duration::from_secs(5)).expect("terminou");
        assert!(!tocador.aberto());
    }

    #[test]
    fn conta_a_musica_e_o_tamanho_e_a_musica_para_quando_ele_termina() {
        use std::os::unix::fs::PermissionsExt;
        let programa = std::env::temp_dir().join(format!("habbostuff-toca-{}.sh", std::process::id()));
        std::fs::write(&programa, "#!/bin/sh\nread conta\necho altura $conta\necho tocando\necho parado\necho novidade\necho altura muita\necho tocando\n").expect("escreveu");
        std::fs::set_permissions(&programa, std::fs::Permissions::from_mode(0o700)).expect("pode rodar");
        let (manda, recebe) = channel();
        let tocador = com(programa.to_str().expect("caminho"));
        tocador.alternar(&de("29"), || (), move |aviso| manda.send(aviso).expect("ouvindo"));
        let ouvido: Vec<_> = recebe.iter().collect();
        std::fs::remove_file(&programa).expect("apagou");
        use Aviso::{Altura, Tocando};
        assert_eq!(ouvido, [Altura, Tocando(true), Tocando(false), Tocando(true), Tocando(false)]);
        assert_eq!(tocador.altura(), 0, "fechado não ocupa lugar");
    }

    #[test]
    fn recebe_o_mesmo_endereco_do_launcher() {
        use std::os::unix::fs::PermissionsExt;
        let programa = std::env::temp_dir().join(format!("habbostuff-onde-{}.sh", std::process::id()));
        let so_se_for_o_nosso = format!("#!/bin/sh\n[ \"${}\" = '{}' ] && echo tocando\n", site::OUTRO_ENDERECO, site::endereco());
        std::fs::write(&programa, so_se_for_o_nosso).expect("escreveu");
        std::fs::set_permissions(&programa, std::fs::Permissions::from_mode(0o700)).expect("pode rodar");
        let (manda, recebe) = channel();
        com(programa.to_str().expect("caminho")).alternar(&de("b"), || (), move |aviso| manda.send(aviso).expect("ouvindo"));
        let ouvido: Vec<_> = recebe.iter().collect();
        std::fs::remove_file(&programa).expect("apagou");
        assert_eq!(ouvido.first(), Some(&Aviso::Tocando(true)));
    }

    #[test]
    fn sem_o_programa_nao_ha_botao() {
        let tocador = Tocador { programa: None, estado: Arc::default() };
        tocador.alternar(&de("b"), || panic!("nada abriu"), drop);
        assert!(!tocador.existe() && !tocador.aberto());
    }
}
