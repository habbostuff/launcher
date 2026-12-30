use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use client::shell::{STALLS, crashes};

const FOLDER: &str = "CRASHES_TEST_FOLDER";
const END: &str = "CRASHES_TEST_END";
const FILE: &str = "crash.log";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("client-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a temporary folder");
        Self(folder)
    }

    fn after(&self, end: &str) -> String {
        let program = std::env::current_exe().expect("this program");
        let mut client = Command::new(program);
        client.args(["--exact", "a_client_that_ends", "--ignored", "--test-threads=1"]).env(FOLDER, &self.0).env(END, end);
        client.stdout(Stdio::null()).stderr(Stdio::null()).status().expect("it runs");
        std::fs::read_to_string(self.0.join(FILE)).unwrap_or_default()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[expect(unconditional_recursion, reason = "it fills the stack to make the system close the program")]
fn fill_the_stack(number: u64) -> u64 {
    let kept = std::hint::black_box([number; 64]);
    fill_the_stack(number + 1) + kept[0]
}

#[test]
#[ignore = "the other tests run it in a program of its own"]
fn a_client_that_ends() {
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else { return };
    let watch = crashes::watch(folder.join(FILE), Some(&folder), STALLS);
    crashes::uses_graphics("Test card");
    match std::env::var(END).as_deref() {
        Ok("error") => panic!("the lamp broke"),
        Ok("fault") => _ = std::hint::black_box(fill_the_stack(0)),
        Ok("killed") => {
            std::thread::sleep(Duration::from_millis(5));
            std::process::abort();
        }
        _ => drop(watch),
    }
}

#[test]
fn a_client_that_closes_leaves_nothing() {
    let folder = Folder::new("closes");
    assert_eq!(folder.after("closed"), "");
    assert_eq!(folder.after("closed"), "");
}

#[test]
fn an_error_is_kept_with_its_place() {
    let folder = Folder::new("error");
    let text = folder.after("error");
    assert!(text.contains("Error: the lamp broke") && text.contains("crashes.rs:"), "{text}");
    assert!(text.contains("Graphics: Test card") && text.contains(", version "), "{text}");
    assert_eq!(folder.after("closed"), text, "it is told once");
}

#[test]
fn who_is_killed_is_told_by_the_next_one() {
    let folder = Folder::new("killed");
    assert_eq!(folder.after("killed"), "");
    let text = folder.after("closed");
    assert!(text.contains("It ended without closing") && text.contains("Graphics: Test card"), "{text}");
    assert_eq!(folder.after("closed"), text, "it is told once");
}

#[cfg(windows)]
#[test]
fn what_the_system_closes_is_kept_with_its_code() {
    let folder = Folder::new("fault");
    let text = folder.after("fault");
    assert!(text.contains("The system closed it: 0xc00000fd in crashes-"), "{text}");
    assert_eq!(folder.after("closed"), text, "it is told once");
}
