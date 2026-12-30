use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::report::{Report, VERSION, date};

const LAST_LINES: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Life {
    version: String,
    started_ms: i64,
    seen_ms: i64,
    graphics: String,
}

impl Life {
    fn encode(&self) -> String {
        let Self { version, started_ms, seen_ms, graphics } = self;
        format!("{version}\n{started_ms}\n{seen_ms}\n{graphics}\n")
    }

    fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let mut next = || lines.next();
        let version = next()?.to_string();
        let (started_ms, seen_ms) = (next()?.parse().ok()?, next()?.parse().ok()?);
        Some(Self { version, started_ms, seen_ms, graphics: next().unwrap_or_default().to_string() })
    }
}

pub struct Mark {
    path: PathBuf,
    file: File,
    life: Life,
}

impl Mark {
    pub fn leave(marks: &Path, now_ms: i64) -> Option<Self> {
        let path = marks.join(std::process::id().to_string());
        let life = Life { version: VERSION.into(), started_ms: now_ms, seen_ms: now_ms, graphics: String::new() };
        let open = || -> io::Result<File> {
            fs::create_dir_all(marks)?;
            let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)?;
            file.lock()?;
            Ok(file)
        };
        let file = open().map_err(|e| log::warn!("{}: {e}", path.display())).ok()?;
        let mut mark = Self { path, file, life };
        mark.write();
        Some(mark)
    }

    pub fn is_seen(&mut self, now_ms: i64) {
        self.life.seen_ms = now_ms;
        self.write();
    }

    pub fn uses_graphics(&mut self, adapter: &str) {
        self.life.graphics = adapter.replace(['\n', '\r'], " ");
        self.write();
    }

    fn write(&mut self) {
        let text = self.life.encode();
        let file = &mut self.file;
        let written = file.seek(SeekFrom::Start(0)).and_then(|_| file.write_all(text.as_bytes())).and_then(|()| file.set_len(text.len() as u64));
        if let Err(e) = written {
            log::warn!("{}: {e}", self.path.display());
        }
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub struct Left(Life);

impl Left {
    pub fn tell(&self, journal: &str) -> String {
        let Life { started_ms, seen_ms, .. } = self.0;
        let mut what = format!(
            "It ended without closing: a crash, the computer was turned off or somebody ended it\nStarted: {}\nLast seen: {}",
            date(started_ms),
            date(seen_ms)
        );
        let dated = journal.lines().filter_map(|line| line.split_once(' ')).filter_map(|(at, said)| Some((at.parse::<i64>().ok()?, said)));
        let lines: Vec<(i64, &str)> = dated.filter(|(at, _)| *at >= started_ms).collect();
        for (at, said) in &lines[lines.len().saturating_sub(LAST_LINES)..] {
            what += &format!("\n{}: {said}", date(*at));
        }
        what
    }

    pub fn report<'a>(&'a self, what: &'a str) -> Report<'a> {
        let Self(life) = self;
        Report { at_ms: life.seen_ms, version: &life.version, graphics: &life.graphics, what }
    }
}

fn take(path: &Path) -> Option<Left> {
    let mut file = OpenOptions::new().read(true).write(true).open(path).ok()?;
    file.try_lock().ok()?;
    let mut text = String::new();
    let read = file.read_to_string(&mut text);
    drop(file);
    let _ = fs::remove_file(path);
    read.ok()?;
    Life::decode(&text).map(Left)
}

pub fn abandoned(marks: &Path) -> Vec<Left> {
    let found = fs::read_dir(marks).into_iter().flatten().flatten();
    let mut left: Vec<Left> = found.filter_map(|entry| take(&entry.path())).collect();
    left.sort_by_key(|left| left.0.seen_ms);
    left
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("crashes-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn who_is_running_or_closed_well_is_not_a_crash() {
        let folder = Folder::new("alive");
        let mark = Mark::leave(&folder.0, 1000).unwrap();
        assert!(abandoned(&folder.0).is_empty());
        drop(mark);
        assert!(abandoned(&folder.0).is_empty());
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[test]
    fn who_ended_without_closing_is_told_once_with_its_last_lines() {
        let folder = Folder::new("ended");
        let life = Life { version: "1.0.0".into(), started_ms: 5000, seen_ms: 9000, graphics: "Test card".into() };
        fs::write(folder.0.join("7"), life.encode()).unwrap();
        let journal = "4000 from another day\n8000 stopped in: game logic\nbroken\n";
        let left = abandoned(&folder.0).remove(0);
        let what = left.tell(journal);
        let report = left.report(&what);
        assert_eq!((report.at_ms, report.version, report.graphics), (9000, "1.0.0", "Test card"));
        assert!(report.what.contains("ended without closing") && report.what.ends_with(": stopped in: game logic"), "{}", report.what);
        assert!(!report.what.contains("another day"));
        assert!(abandoned(&folder.0).is_empty());
    }
}
