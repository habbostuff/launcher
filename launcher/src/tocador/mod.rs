//! O tocador do "Ouvir junto", por cima do jogo. Só existe enquanto está aberto: fechado, não gasta nada.
//! A página é a mesma em todo lugar (pasta `tocador`); o que muda é quem a mostra.

#[cfg(windows)]
mod janela;
#[cfg(target_os = "macos")]
mod programa;
#[cfg(any(windows, test))]
mod rede;

#[cfg(windows)]
pub use janela::{NAVEGADOR, PAGINA, Tocador, atender};
#[cfg(target_os = "macos")]
pub use programa::Tocador;

/// O que mudou no tocador aberto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aviso {
    Tocando(bool),
    /// Está em `Tocador::altura`.
    Altura,
}
