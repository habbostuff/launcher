use std::fmt::{self, Display, Formatter};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use jiff::Timestamp;
use jiff::tz::TimeZone;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LARGEST: usize = 256 * 1024;
const HEAD: &str = "=== ";

pub struct Report<'a> {
    pub at_ms: i64,
    pub version: &'a str,
    pub graphics: &'a str,
    pub what: &'a str,
}

pub fn date(at_ms: i64) -> String {
    let at = Timestamp::from_millisecond(at_ms).unwrap_or_default().to_zoned_datetime(TimeZone::system());
    at.strftime("%Y-%m-%d %H:%M:%S %:z").to_string()
}

impl Display for Report<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { at_ms, version, graphics, what } = self;
        writeln!(f, "{HEAD}{}, version {version}, {} {}", date(*at_ms), std::env::consts::OS, std::env::consts::ARCH)?;
        if !graphics.is_empty() {
            writeln!(f, "Graphics: {graphics}")?;
        }
        writeln!(f, "{}\n", what.trim_end())
    }
}

fn latest(text: &str, room: usize) -> &str {
    let start = text.len().saturating_sub(room);
    if start == 0 {
        return text;
    }
    text.match_indices(HEAD).map(|(at, _)| at).find(|&at| at >= start && text[..at].ends_with('\n')).map_or("", |at| &text[at..])
}

pub fn append(file: &Path, report: &Report) {
    let entry = report.to_string();
    let known = fs::read(file).unwrap_or_default();
    let written = if known.len() + entry.len() > LARGEST {
        let known = String::from_utf8_lossy(&known);
        fs::write(file, format!("{}{entry}", latest(&known, LARGEST / 2)))
    } else {
        OpenOptions::new().create(true).append(true).open(file).and_then(|mut file| file.write_all(entry.as_bytes()))
    };
    if let Err(e) = written {
        log::error!("{}: {e}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::super::mark::tests::Folder;
    use super::*;

    fn report(what: &str) -> Report<'_> {
        Report { at_ms: 1_700_000_000_000, version: "1.0.0", graphics: "Test card", what }
    }

    #[test]
    fn each_crash_is_added_with_its_date() {
        let folder = Folder::new("report");
        let file = folder.0.join("crash.log");
        append(&file, &report("the first"));
        append(&file, &report("the second"));
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("=== 2023-11-1").count(), 2, "{text}");
        assert!(text.contains(", version 1.0.0, ") && text.contains("Graphics: Test card\nthe first\n\n==="), "{text}");
    }

    #[test]
    fn a_long_file_loses_its_oldest_crashes_whole() {
        let folder = Folder::new("long-report");
        let file = folder.0.join("crash.log");
        let long = "x".repeat(LARGEST / 5);
        for number in 0..9 {
            append(&file, &report(&format!("number {number} {long}")));
        }
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.len() <= LARGEST && text.starts_with(HEAD), "{}", text.len());
        assert!(text.contains("number 8") && !text.contains("number 0"));
    }
}
