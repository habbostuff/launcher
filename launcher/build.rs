use std::path::Path;
use std::process::Command;

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        pagina_do_tocador();
    }
    println!("cargo:rerun-if-env-changed=HABBOSTUFF_SITE");
    println!("cargo:rerun-if-changed=ui/krisp.js");
    let entrega = std::env::var("PROFILE").is_ok_and(|p| p == "release");
    assert!(!entrega || Path::new("ui/krisp.js").exists(), "falta o filtro de ruído: npm ci --prefix voz && node voz/montar.mjs");
    tauri_build::build();
}

/// No Windows a página do tocador vai dentro do programa. No Mac, ela vai no app do tocador (`tocador/montar.sh`).
fn pagina_do_tocador() {
    println!("cargo:rerun-if-changed=tocador");
    println!("cargo:rerun-if-changed=../src/juntos");
    let saida = Path::new(&std::env::var_os("OUT_DIR").expect("a pasta da montagem")).join("tocador.html");
    let certo = Command::new("node").arg("tocador/pagina.mjs").arg(saida).status().is_ok_and(|s| s.success());
    assert!(certo, "a página do tocador precisa do Node 22.13 ou mais novo");
}
