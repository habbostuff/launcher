use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::build;
use crate::output::Mixer;

const RETRY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    Lost,
    Stop,
}

pub(crate) struct Device {
    signals: Sender<Signal>,
    live: Arc<AtomicBool>,
}

impl Device {
    pub(crate) fn is_live(&self) -> bool {
        self.live.load(Ordering::Acquire)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
    }
}

pub(crate) fn allowed() -> bool {
    true
}

pub(crate) fn start(mixer: Arc<Mutex<Mixer>>, wanted: Option<String>) -> Result<Device, String> {
    let (signals, received) = channel();
    let device = Device { signals: signals.clone(), live: Arc::default() };
    let live = device.live.clone();
    let open = move || {
        let signals = signals.clone();
        build(mixer.clone(), wanted.as_deref(), move || {
            let _ = signals.send(Signal::Lost);
        })
    };
    std::thread::Builder::new().name("audio".into()).spawn(move || supervise(open, &received, &live, RETRY)).map_err(|e| e.to_string())?;
    Ok(device)
}

fn supervise<S>(open: impl Fn() -> Result<S, String>, signals: &Receiver<Signal>, live: &AtomicBool, retry: Duration) {
    let mut is_silent = false;
    loop {
        if signals.try_iter().any(|signal| signal == Signal::Stop) {
            return;
        }
        match open() {
            Ok(stream) => {
                is_silent = false;
                live.store(true, Ordering::Release);
                let signal = signals.recv();
                live.store(false, Ordering::Release);
                drop(stream);
                if signal != Ok(Signal::Lost) {
                    return;
                }
            }
            Err(e) => {
                if !std::mem::replace(&mut is_silent, true) {
                    log::warn!("no audio output, sound runs silent: {e}");
                }
                if matches!(signals.recv_timeout(retry), Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected)) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn a_lost_output_opens_again_until_it_is_stopped() {
        let (sender, received) = channel();
        let live = AtomicBool::new(false);
        let attempts = RefCell::new(0);
        let open = || {
            *attempts.borrow_mut() += 1;
            let signal = match *attempts.borrow() {
                1 => Signal::Lost,
                2 => return Err("the output is not ready yet".to_string()),
                _ => Signal::Stop,
            };
            sender.send(signal).map_err(|e| e.to_string())
        };
        supervise(open, &received, &live, Duration::from_millis(1));
        assert_eq!(*attempts.borrow(), 3);
        assert!(!live.load(Ordering::Acquire));
    }

    #[test]
    fn a_stopped_output_is_not_opened() {
        let (sender, received) = channel();
        sender.send(Signal::Stop).unwrap();
        let open = || -> Result<(), String> { panic!("opened after the stop") };
        supervise(open, &received, &AtomicBool::new(false), RETRY);
    }
}
