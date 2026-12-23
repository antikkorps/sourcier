//! What can only be seen from inside: a commit stopped at each of its
//! steps, a process that changes directory, and the holes a writer keeps.
//! The child is this test binary run again on one test, told what to do by
//! the environment and by its input: no sleep, no chance.

use super::writer::Step;
use super::{FILE, Page, Passage, SCRATCH, Writer};
use crate::{Limits, Scan, Settings};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const ROLE: &str = "INDEXALL_TEST_ROLE";
const DIR: &str = "INDEXALL_TEST_DIR";
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A directory this call created and nobody else has.
fn dir() -> PathBuf {
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("indexall-unit-{}-{n}", std::process::id()));
        match std::fs::create_dir(&d) {
            Ok(()) => return std::fs::canonicalize(d).unwrap(),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{e}"),
        }
    }
}

fn page(url: &str, text: &str) -> Page {
    let passage = Passage {
        text: text.into(),
        start: 0,
        end: text.len() as u64,
        preformatted: false,
    };
    Page {
        url: url.into(),
        title: String::new(),
        retrieved_at: 0,
        page_sha256: "0".repeat(64),
        passages: vec![passage],
    }
}

fn committed(d: &Path, pages: &[Page]) -> Vec<u8> {
    let mut w = Writer::open(d, &Settings::default()).unwrap();
    pages.iter().for_each(|p| w.replace(p.clone()).unwrap());
    w.commit().unwrap();
    std::fs::read(d.join(FILE)).unwrap()
}

/// The child's part, by its role.
#[test]
fn child() {
    let (Ok(role), Ok(dir)) = (std::env::var(ROLE), std::env::var(DIR)) else {
        return;
    };
    let wait = || {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
    };
    if role == "commit" {
        // Commit a second page, stopping at each step until told to go on.
        let mut w = Writer::open(dir.as_ref(), &Settings::default()).unwrap();
        w.replace(page("new", "added by the child")).unwrap();
        let mut reached = |step: Step| {
            println!("\n{step:?}");
            wait();
        };
        w.commit_until(&mut reached).unwrap();
    } else {
        // Take `store` under the directory given, by a relative path, then move away and commit.
        std::env::set_current_dir(Path::new(&dir).join("here")).unwrap();
        let mut w = Writer::open("store".as_ref(), &Settings::default()).unwrap();
        w.replace(page("first", "before moving")).unwrap();
        w.commit().unwrap();
        std::env::set_current_dir(Path::new(&dir).join("elsewhere")).unwrap();
        w.replace(page("second", "after moving")).unwrap();
        w.commit().unwrap();
    }
}

fn spawn(role: &str, dir: &Path) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "store::tests::child",
            "--nocapture",
            "--test-threads=1",
        ])
        .envs([(ROLE, role.as_ref()), (DIR, dir.as_os_str())])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    (child, out)
}

/// Lets the child run to `step`, answering the steps before it.
fn until(step: Step, child: &mut Child, out: &mut BufReader<ChildStdout>) {
    let mut line = String::new();
    loop {
        line.clear();
        assert_ne!(
            out.read_line(&mut line).unwrap(),
            0,
            "the child ended before {step:?}"
        );
        if line.trim() == format!("{step:?}") {
            return;
        }
        if [Step::HalfWritten, Step::Flushed, Step::Renamed]
            .iter()
            .any(|s| line.trim() == format!("{s:?}"))
        {
            child.stdin.as_mut().unwrap().write_all(b"go\n").unwrap();
        }
    }
}

#[test]
fn a_commit_killed_at_each_step_leaves_the_old_file_or_the_new_whole() {
    let new = committed(
        &dir(),
        &[
            page("old", "there before"),
            page("new", "added by the child"),
        ],
    );
    for (step, published) in [
        (Step::HalfWritten, false),
        (Step::Flushed, false),
        (Step::Renamed, true),
    ] {
        let d = dir();
        let old = committed(&d, &[page("old", "there before")]);
        let (mut child, mut out) = spawn("commit", &d);
        until(step, &mut child, &mut out);
        child.kill().unwrap();
        child.wait().unwrap();
        let found = std::fs::read(d.join(FILE)).unwrap();
        assert!(
            found == if published { new.clone() } else { old.clone() },
            "killed at {step:?}"
        );
        // The store is free again, and what the kill left beside it is cleared.
        let w = Writer::open(&d, &Settings::default()).unwrap();
        assert!(!d.join(SCRATCH).exists(), "after {step:?}");
        drop(w);
        let read = Scan::open(&d, Limits::default()).unwrap();
        assert_eq!(
            read.pages().len(),
            if published { 2 } else { 1 },
            "after {step:?}"
        );
    }
}

#[test]
fn a_writer_keeps_writing_to_the_store_it_locked_when_the_process_moves() {
    let d = dir();
    for sub in ["here", "elsewhere"] {
        std::fs::create_dir(d.join(sub)).unwrap();
    }
    // Another store under the same relative name where the process will go.
    let other = committed(
        &d.join("elsewhere").join("store"),
        &[page("theirs", "not to be touched")],
    );
    let (mut child, _out) = spawn("moves", &d);
    assert!(child.wait().unwrap().success());
    assert!(std::fs::read(d.join("elsewhere").join("store").join(FILE)).unwrap() == other);
    let ours = Scan::open(&d.join("here").join("store"), Limits::default()).unwrap();
    assert_eq!(
        ours.pages()
            .iter()
            .map(|p| p.url.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
}

#[test]
fn the_holes_a_writer_keeps_stay_within_twice_its_pages() {
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    for i in 0..10_000 {
        w.replace(page(["a", "b", "c"][i % 3], &format!("revision {i}")))
            .unwrap();
        let (slots, live) = w.slots();
        assert!(
            slots <= 2 * live + 17,
            "{slots} slots for {live} pages at {i}"
        );
    }
    w.commit().unwrap();
    let fresh = committed(
        &dir(),
        &[
            page("b", "revision 9997"),
            page("c", "revision 9998"),
            page("a", "revision 9999"),
        ],
    );
    assert!(std::fs::read(d.join(FILE)).unwrap() == fresh);
}
