//! A área de transferência. Só lemos o que for copiado depois que a pessoa tocou em Jogar: o contador muda a cada
//! cópia e não mostra o conteúdo, então o que já estava lá nunca é lido.

pub use sistema::{contador, ler, limpar};

#[cfg(target_os = "macos")]
mod sistema {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};

    pub fn contador() -> isize {
        autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount())
    }

    pub fn ler() -> Option<String> {
        // SAFETY: constante do AppKit, sempre presente.
        autoreleasepool(|_| NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString }).map(|t| t.to_string()))
    }

    pub fn limpar() {
        autoreleasepool(|_| {
            NSPasteboard::generalPasteboard().clearContents();
        });
    }
}

#[cfg(windows)]
mod sistema {
    use std::ptr::null_mut;
    use std::time::Duration;

    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

    /// Só um programa por vez a abre, e quem acabou de copiar pode ainda estar com ela.
    const TENTATIVAS: u32 = 10;
    const ENTRE_TENTATIVAS: Duration = Duration::from_millis(20);

    struct Aberta;

    impl Aberta {
        fn abrir() -> Option<Self> {
            (0..TENTATIVAS).find_map(|vez| {
                if vez > 0 {
                    std::thread::sleep(ENTRE_TENTATIVAS);
                }
                // SAFETY: pode ser aberta sem janela; quem abriu é quem fecha, no `drop`.
                (unsafe { OpenClipboard(null_mut()) } != 0).then(|| Self)
            })
        }
    }

    impl Drop for Aberta {
        fn drop(&mut self) {
            // SAFETY: está aberta por nós.
            unsafe { CloseClipboard() };
        }
    }

    pub fn contador() -> u32 {
        // SAFETY: só devolve um número.
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn ler() -> Option<String> {
        let _aberta = Aberta::abrir()?;
        // SAFETY: com ela aberta o texto não muda, e o tamanho lido é o que o sistema informa.
        unsafe {
            let guardado = GetClipboardData(u32::from(CF_UNICODETEXT));
            if guardado.is_null() {
                return None;
            }
            let letras = GlobalLock(guardado).cast::<u16>();
            if letras.is_null() {
                return None;
            }
            let todas = std::slice::from_raw_parts(letras, GlobalSize(guardado) / 2);
            let texto = String::from_utf16_lossy(todas.split(|c| *c == 0).next().unwrap_or_default());
            GlobalUnlock(guardado);
            Some(texto)
        }
    }

    pub fn limpar() {
        if let Some(_aberta) = Aberta::abrir() {
            // SAFETY: está aberta por nós.
            unsafe { EmptyClipboard() };
        }
    }
}
