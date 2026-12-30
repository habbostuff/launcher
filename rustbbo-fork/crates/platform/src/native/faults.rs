use crate::exchange::Fault;

#[cfg(windows)]
pub fn watch(tell: fn(&Fault)) {
    super::windows::watch_faults(tell);
}

#[cfg(not(windows))]
pub fn watch(_: fn(&Fault)) {}
