mod mark;
mod report;

use std::backtrace::Backtrace;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use platform::clock::unix_millis;
use platform::faults::{self, Fault};

use self::mark::Mark;
use self::report::{Report, append};

const SEEN_EVERY: Duration = Duration::from_secs(30);
const MARKS: &str = "running";
const MOST_ERRORS: u32 = 10;

static WATCHED: OnceLock<Arc<Mutex<Watched>>> = OnceLock::new();

struct Watched {
    file: PathBuf,
    graphics: String,
    mark: Option<Mark>,
    errors: u32,
}

impl Watched {
    fn write(&self, what: String) {
        append(&self.file, &Report { at_ms: unix_millis(), version: report::VERSION, graphics: &self.graphics, what: &what });
    }
}

pub struct Watch(());

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(mut watched) = watched() {
            watched.mark = None;
        }
    }
}

fn watched() -> Option<MutexGuard<'static, Watched>> {
    WATCHED.get().map(|watched| watched.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn watch(file: PathBuf, cache: Option<&Path>, journal: &str) -> Watch {
    let marks = cache.map(|cache| cache.join(MARKS));
    if let Some((marks, cache)) = marks.as_deref().zip(cache) {
        for left in mark::abandoned(marks) {
            let lines = std::fs::read_to_string(cache.join(journal)).unwrap_or_default();
            append(&file, &left.report(&left.tell(&lines)));
        }
    }
    let mark = marks.and_then(|marks| Mark::leave(&marks, unix_millis()));
    if WATCHED.set(Arc::new(Mutex::new(Watched { file, graphics: String::new(), mark, errors: 0 }))).is_err() {
        return Watch(());
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        write_panic(panic);
        usual(panic);
    }));
    faults::watch(write_fault);
    stay_seen();
    Watch(())
}

pub fn uses_graphics(adapter: &str) {
    let Some(mut watched) = watched() else { return };
    watched.graphics = adapter.to_string();
    if let Some(mark) = &mut watched.mark {
        mark.uses_graphics(adapter);
    }
}

fn stay_seen() {
    let spawned = std::thread::Builder::new().name("crashes".into()).spawn(|| {
        loop {
            std::thread::sleep(SEEN_EVERY);
            let Some(mut watched) = watched() else { return };
            let Some(mark) = &mut watched.mark else { return };
            mark.is_seen(unix_millis());
        }
    });
    if let Err(e) = spawned {
        log::warn!("crashes: {e}");
    }
}

fn write_panic(panic: &PanicHookInfo) {
    let Some(mut watched) = WATCHED.get().and_then(|watched| watched.try_lock().ok()) else { return };
    watched.errors += 1;
    if watched.errors > MOST_ERRORS {
        return;
    }
    let said = panic.payload_as_str().unwrap_or("without a message");
    let place = panic.location().map_or_else(|| "unknown".to_string(), ToString::to_string);
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("without a name");
    watched.write(format!("Error: {said}\nAt: {place}, in the thread {name}\n{}", Backtrace::force_capture()));
}

fn write_fault(fault: &Fault) {
    let Some(mut watched) = WATCHED.get().and_then(|watched| watched.try_lock().ok()) else { return };
    watched.write(format!("The system closed it: {:#010x} in {} at {:#x}", fault.code, fault.module, fault.offset));
    watched.mark = None;
}
