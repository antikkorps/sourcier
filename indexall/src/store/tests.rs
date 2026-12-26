//! What can only be seen from inside: a commit stopped at each of its
//! steps, a process that changes directory, and the holes a writer keeps.
//! The child is this test binary run again on one test, told what to do by
//! the environment and by its input: no sleep, no chance.

use super::test_support::{committed, dir, page};
use super::writer::Step;
use super::{FILE, SCRATCH, Writer};
use crate::{Limits, Scan, Settings};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

const ROLE: &str = "INDEXALL_TEST_ROLE";
const DIR: &str = "INDEXALL_TEST_DIR";

/// The child's part, by its role.
#[test]
fn child() {
    let (Ok(role), Ok(dir)) = (std::env::var(ROLE), std::env::var(DIR)) else {
        return;
    };
    let wait = || {
        let mut line = String::new();
        // The end of the input is no word to go on: the parent closed it,
        // which `Child::wait` does before the kill it sent has landed. Read
        // as "go on", it let a child "killed at Flushed" rename (#82).
        if std::io::stdin().read_line(&mut line).unwrap() == 0 {
            std::process::exit(3);
        }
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
            read.pages().unwrap().len(),
            if published { 2 } else { 1 },
            "after {step:?}"
        );
    }
}

#[test]
fn a_child_whose_input_closes_goes_no_further() {
    // The parent of a stopped child may close its input before the child is
    // gone: `Child::wait` does, and a kill is not instant. An end of input
    // read as "go on" let the child rename after it was "killed at Flushed"
    // (#82): the file was whole and new, and the test said it must be old.
    let d = dir();
    let old = committed(&d, &[page("old", "there before")]);
    let (mut child, mut out) = spawn("commit", &d);
    until(Step::Flushed, &mut child, &mut out);
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    assert!(!status.success(), "the child went on to the end");
    assert!(std::fs::read(d.join(FILE)).unwrap() == old);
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
            .unwrap()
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
