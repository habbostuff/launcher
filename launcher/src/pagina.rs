//! Mantém a página do launcher acordada durante a chamada, mesmo com o jogo por cima dela. No Mac, página coberta conta como
//! escondida, e o microfone só abre em página que está à vista: o pedido ficava parado até a pessoa trazer o launcher para a frente.
//! Fora da chamada ela volta a dormir quando é coberta, para não gastar nada.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_app_kit::NSWindowDidChangeOcclusionStateNotification;
use objc2_foundation::NSNotificationCenter;
use tauri::{AppHandle, Manager};

static ACORDADA: AtomicBool = AtomicBool::new(false);

pub fn acordar(app: &AppHandle, sim: bool) {
    if ACORDADA.swap(sim, Ordering::Relaxed) == sim {
        return;
    }
    let Some(janela) = app.get_webview_window("main") else { return };
    let _ = janela.with_webview(move |w| {
        // SAFETY: os dois ponteiros são da janela principal, viva enquanto isto roda, e isto roda na linha principal.
        // A opção não é documentada pela Apple: se um macOS novo a tirar, a chamada volta a pedir o launcher à vista.
        unsafe {
            let (Some(pagina), Some(janela)) = (w.inner().cast::<AnyObject>().as_ref(), w.ns_window().cast::<AnyObject>().as_ref()) else {
                return;
            };
            let existe: bool = msg_send![pagina, respondsToSelector: sel!(_setWindowOcclusionDetectionEnabled:)];
            if existe {
                let _: () = msg_send![pagina, _setWindowOcclusionDetectionEnabled: !sim];
                // A página só confere se está à vista quando a janela avisa que algo mudou.
                NSNotificationCenter::defaultCenter()
                    .postNotificationName_object(NSWindowDidChangeOcclusionStateNotification, Some(janela));
            }
        }
    });
}
