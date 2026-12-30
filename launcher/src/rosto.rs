//! O retrato que aparece na ficha do jogo: o busto da figurinha sobre o amarelo do HabboStuff, já no tamanho exato da tela.
//! Fica pronto na pasta do jogo, que só abre o arquivo: quem baixa, converte e recorta é o launcher.

use std::fs;
use std::path::{Path, PathBuf};

use crate::site::{self, Figurinha};
use crate::{dados, rust};

/// O lugar do boneco na ficha, nas medidas do jogo.
const LARGURA: usize = 78;
const ALTURA: usize = 126;
const LARGURA_DO_BUSTO: usize = 84;
const TOPO: usize = 5;
const CANTO: f32 = 5.0;
const FUNDO: [u8; 3] = [0xff, 0xc2, 0x1f];
const MAIOR_ESCALA: u32 = 4;
const GUARDADOS: usize = 200;
/// Um retrato de verdade ocupa cerca de 1 MB aberto.
#[cfg(not(target_os = "macos"))]
const MAIOR_RETRATO: usize = 64 << 20;

struct Imagem {
    largura: usize,
    altura: usize,
    pontos: Vec<u8>,
}

/// O nome sai do endereço, que muda quando o retrato muda. Só letras, números e traço: vira nome de arquivo.
fn nome(f: &Figurinha, escala: u32) -> Option<String> {
    let url = tauri::Url::parse(&f.endereco).ok()?;
    let ultimo = url.path_segments()?.next_back()?.split('.').next()?.to_owned();
    let limpo = !ultimo.is_empty() && ultimo.len() <= 80 && ultimo.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    limpo.then(|| format!("{ultimo}-{escala}x.png"))
}

/// Devolve o nome do arquivo pronto, dentro da pasta de retratos do jogo.
pub fn preparar(f: &Figurinha, escala: u32) -> Result<String, String> {
    let escala = escala.clamp(1, MAIOR_ESCALA);
    let nome = nome(f, escala).ok_or("endereço de retrato estranho")?;
    let pasta = rust::retratos();
    let pronto = pasta.join(&nome);
    if !pronto.is_file() {
        fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
        let imagem = converter(&site::baixar_imagem(&f.endereco)?, &pasta.join(format!("{nome}.baixado")), LARGURA_DO_BUSTO * escala as usize)?;
        dados::gravar_inteiro(&pronto, &em_png(&montar(&imagem, escala as usize))?)?;
        arrumar(&pasta);
    }
    Ok(nome)
}

/// O próprio Mac lê WebP e reduz com qualidade: não precisamos de mais uma biblioteca.
#[cfg(target_os = "macos")]
fn converter(webp: &[u8], rascunho: &Path, largura: usize) -> Result<Imagem, String> {
    use std::process::{Command, Stdio};
    let saida = rascunho.with_extension("reduzido");
    let feito = || -> Result<Imagem, String> {
        fs::write(rascunho, webp).map_err(|e| e.to_string())?;
        let certo = Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "--resampleWidth", &largura.to_string()])
            .arg(rascunho)
            .arg("--out")
            .arg(&saida)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if certo { ler_png(&saida) } else { Err("o Mac não leu o retrato".into()) }
    };
    let r = feito();
    let _ = fs::remove_file(rascunho);
    let _ = fs::remove_file(saida);
    r
}

/// Os outros sistemas não leem WebP sozinhos.
#[cfg(not(target_os = "macos"))]
fn converter(webp: &[u8], _rascunho: &Path, largura: usize) -> Result<Imagem, String> {
    let mut leitor = image_webp::WebPDecoder::new(std::io::Cursor::new(webp)).map_err(|e| e.to_string())?;
    let (l, a) = leitor.dimensions();
    let mut pontos = vec![0; leitor.output_buffer_size().filter(|b| *b <= MAIOR_RETRATO).ok_or("retrato grande demais")?];
    leitor.read_image(&mut pontos).map_err(|e| e.to_string())?;
    if !leitor.has_alpha() {
        pontos = pontos.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    }
    Ok(reduzir(&Imagem { largura: l as usize, altura: a as usize, pontos }, largura))
}

/// Quais pontos de `de` formam cada ponto de `para`, e com que peso cada um.
#[cfg(any(not(target_os = "macos"), test))]
fn pesos(de: usize, para: usize) -> Vec<(usize, Vec<f32>)> {
    let escala = de as f32 / para as f32;
    let raio = escala.max(1.0);
    let um = |i: usize| {
        let centro = (i as f32 + 0.5) * escala;
        let (inicio, fim) = (((centro - raio).floor().max(0.0)) as usize, ((centro + raio).ceil() as usize).min(de));
        let brutos: Vec<f32> = (inicio..fim).map(|j| (1.0 - (j as f32 + 0.5 - centro).abs() / raio).max(0.0)).collect();
        let soma: f32 = brutos.iter().sum();
        (inicio, brutos.into_iter().map(|p| p / soma).collect())
    };
    (0..para).map(um).collect()
}

/// Muda o tamanho sem perder a proporção. A cor pesa pelo que ela aparece: ponto transparente não suja a borda.
#[cfg(any(not(target_os = "macos"), test))]
fn reduzir(i: &Imagem, largura: usize) -> Imagem {
    let altura = ((i.altura * largura) as f32 / i.largura as f32).round().max(1.0) as usize;
    let (colunas, linhas) = (pesos(i.largura, largura), pesos(i.altura, altura));
    let mut deitada = Vec::with_capacity(largura * i.altura);
    for linha in i.pontos.chunks_exact(i.largura * 4) {
        deitada.extend(colunas.iter().map(|(inicio, pesos)| {
            let mut soma = [0f32; 4];
            for (p, peso) in linha[inicio * 4..].as_chunks::<4>().0.iter().zip(pesos) {
                let forca = f32::from(p[3]) * peso;
                for (s, cor) in soma.iter_mut().zip(p) {
                    *s += f32::from(*cor) * forca;
                }
                soma[3] += forca - f32::from(p[3]) * forca;
            }
            soma
        }));
    }
    let mut pontos = Vec::with_capacity(largura * altura * 4);
    for (inicio, pesos) in &linhas {
        for x in 0..largura {
            let mut soma = [0f32; 4];
            for (y, peso) in (*inicio..).zip(pesos) {
                for (s, v) in soma.iter_mut().zip(deitada[y * largura + x]) {
                    *s += v * peso;
                }
            }
            let forca = soma[3].max(f32::EPSILON);
            pontos.extend([soma[0] / forca, soma[1] / forca, soma[2] / forca, soma[3]].map(|v| v.round() as u8));
        }
    }
    Imagem { largura, altura, pontos }
}

#[cfg(any(target_os = "macos", test))]
fn ler_png(arquivo: &Path) -> Result<Imagem, String> {
    let aberto = fs::File::open(arquivo).map_err(|e| e.to_string())?;
    let mut leitor = png::Decoder::new(std::io::BufReader::new(aberto));
    leitor.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut leitor = leitor.read_info().map_err(|e| e.to_string())?;
    let mut pontos = vec![0; leitor.output_buffer_size().ok_or("retrato grande demais")?];
    let quadro = leitor.next_frame(&mut pontos).map_err(|e| e.to_string())?;
    if quadro.color_type != png::ColorType::Rgba {
        return Err("retrato sem cores".into());
    }
    pontos.truncate(quadro.buffer_size());
    Ok(Imagem { largura: quadro.width as usize, altura: quadro.height as usize, pontos })
}

/// Quanto do ponto fica dentro do canto arredondado, de 0 a 1.
fn dentro(x: usize, y: usize, largura: usize, altura: usize, raio: f32) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let dx = (raio - px).max(px - (largura as f32 - raio)).max(0.0);
    let dy = (raio - py).max(py - (altura as f32 - raio)).max(0.0);
    (raio - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)
}

fn montar(busto: &Imagem, escala: usize) -> Imagem {
    let (largura, altura) = (LARGURA * escala, ALTURA * escala);
    let sobra = busto.largura.saturating_sub(largura) / 2;
    let recuo = largura.saturating_sub(busto.largura) / 2;
    let mut pontos = Vec::with_capacity(largura * altura * 4);
    for y in 0..altura {
        for x in 0..largura {
            let origem = y
                .checked_sub(TOPO * escala)
                .filter(|y| *y < busto.altura)
                .zip((x + sobra).checked_sub(recuo).filter(|x| *x < busto.largura))
                .map(|(y, x)| (y * busto.largura + x) * 4);
            let (cor, forca) = origem.map_or(([0; 3], 0), |i| ([busto.pontos[i], busto.pontos[i + 1], busto.pontos[i + 2]], u32::from(busto.pontos[i + 3])));
            for (frente, fundo) in cor.into_iter().zip(FUNDO) {
                pontos.push(((u32::from(frente) * forca + u32::from(fundo) * (255 - forca) + 127) / 255) as u8);
            }
            pontos.push((dentro(x, y, largura, altura, CANTO * escala as f32) * 255.0).round() as u8);
        }
    }
    Imagem { largura, altura, pontos }
}

fn em_png(i: &Imagem) -> Result<Vec<u8>, String> {
    let mut saida = Vec::new();
    let mut escritor = png::Encoder::new(&mut saida, i.largura as u32, i.altura as u32);
    escritor.set_color(png::ColorType::Rgba);
    escritor.set_depth(png::BitDepth::Eight);
    let mut escritor = escritor.write_header().map_err(|e| e.to_string())?;
    escritor.write_image_data(&i.pontos).map_err(|e| e.to_string())?;
    escritor.finish().map_err(|e| e.to_string())?;
    Ok(saida)
}

/// Só os mais recentes ficam: a pasta nunca passa de alguns megabytes.
fn arrumar(pasta: &Path) {
    let Ok(lista) = fs::read_dir(pasta) else { return };
    let mut arquivos: Vec<(std::time::SystemTime, PathBuf)> =
        lista.flatten().filter_map(|a| Some((a.metadata().ok()?.modified().ok()?, a.path()))).filter(|(_, p)| p.extension().is_some_and(|e| e == "png")).collect();
    arquivos.sort_unstable_by(|a, b| b.cmp(a));
    for (_, velho) in arquivos.iter().skip(GUARDADOS) {
        let _ = fs::remove_file(velho);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn figurinha(endereco: &str) -> Figurinha {
        Figurinha { nick: "Lua".into(), endereco: endereco.into(), largura: 285, altura: 896 }
    }

    #[test]
    fn o_nome_do_arquivo_nunca_sai_da_pasta() {
        assert_eq!(nome(&figurinha("https://r/e64d-my3.webp"), 2).as_deref(), Some("e64d-my3-2x.png"));
        for ruim in ["https://r/", "https://r/..%2Fx.webp", "https://r/a%20b.webp", "nada"] {
            assert_eq!(nome(&figurinha(ruim), 2), None, "{ruim}");
        }
    }

    #[test]
    fn o_busto_vai_sobre_o_amarelo_e_o_canto_e_redondo() {
        let (largura, altura) = (LARGURA_DO_BUSTO * 2, 100);
        let busto = Imagem { largura, altura, pontos: [10, 20, 30, 255].repeat(largura * altura) };
        let pronto = montar(&busto, 2);
        let ponto = |x: usize, y: usize| &pronto.pontos[(y * pronto.largura + x) * 4..][..4];
        assert_eq!((pronto.largura, pronto.altura, pronto.pontos.len()), (156, 252, 156 * 252 * 4));
        assert_eq!(ponto(0, 0)[3], 0);
        assert_eq!(ponto(78, 2), [0xff, 0xc2, 0x1f, 255]);
        assert_eq!(ponto(78, 20), [10, 20, 30, 255]);
        assert_eq!(ponto(78, 200), [0xff, 0xc2, 0x1f, 255]);
    }

    /// Baixa e recorta de verdade: `HOME=/pasta/descartavel RETRATO=https://... cargo test -- --ignored retrato_de_verdade`.
    #[test]
    #[ignore = "usa a internet"]
    fn retrato_de_verdade_fica_pronto_e_a_segunda_vez_e_imediata() {
        let f = figurinha(&std::env::var("RETRATO").expect("o endereço de um retrato"));
        let comeco = std::time::Instant::now();
        let nome = preparar(&f, 2).expect("devia preparar");
        let primeira = comeco.elapsed();
        assert_eq!(preparar(&f, 2), Ok(nome.clone()));
        eprintln!("primeira vez {primeira:?}, segunda {:?}", comeco.elapsed() - primeira);
        let i = ler_png(&rust::retratos().join(nome)).expect("lê");
        assert_eq!((i.largura, i.altura), (156, 252));
    }

    #[test]
    fn muda_de_tamanho_sem_sujar_a_borda() {
        // Metade de cima vermelha, metade de baixo transparente com um verde que não deve aparecer.
        let pontos = [[200, 0, 0, 255].repeat(8 * 8), [0, 255, 0, 0].repeat(8 * 8)].concat();
        let i = Imagem { largura: 8, altura: 16, pontos };
        for (largura, altura) in [(4, 8), (16, 32), (3, 6)] {
            let menor = reduzir(&i, largura);
            assert_eq!((menor.largura, menor.altura, menor.pontos.len()), (largura, altura, largura * altura * 4));
            assert_eq!(menor.pontos[..4], [200, 0, 0, 255]);
            assert_eq!(menor.pontos[menor.pontos.len() - 1], 0);
            assert!(menor.pontos.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || (p[0] == 200 && p[1] == 0)), "{largura}");
        }
    }

    #[test]
    fn um_png_vai_e_volta() {
        let pasta = std::env::temp_dir().join(format!("habbostuff-rosto-{}", std::process::id()));
        fs::create_dir_all(&pasta).expect("pasta");
        let i = Imagem { largura: 2, altura: 1, pontos: vec![1, 2, 3, 255, 4, 5, 6, 0] };
        fs::write(pasta.join("a.png"), em_png(&i).expect("png")).expect("grava");
        let lida = ler_png(&pasta.join("a.png")).expect("lê");
        assert_eq!((lida.largura, lida.altura, lida.pontos), (2, 1, i.pontos));
        fs::remove_dir_all(pasta).expect("limpa");
    }
}
