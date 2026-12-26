//! Two real processes on one store. The child is this test binary run again
//! on one test, told what to do by the environment and by its input: no
//! sleep, no chance, and nothing leaves the machine.

use indexall::{Error, Limits, Scan, Settings, Writer};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

mod common;
use common::{dir, page};

const DIR: &str = "INDEXALL_TEST_CHILD_DIR";

/// The child's part: take the store, commit one page, say so, hold the
/// writer with a second page uncommitted until told to go on.
#[test]
fn child() {
    let Ok(dir) = std::env::var(DIR) else { return };
    let mut w = Writer::open(dir.as_ref(), &Settings::default()).unwrap();
    w.replace(page("from-child", &["committed"])).unwrap();
    w.commit().unwrap();
    w.replace(page("pending", &["never committed"])).unwrap();
    println!("\nholding");
    let mut line = String::new();
    // The end of the input is no word to go on (#82): a parent that kills
    // this process closes its input before the kill has landed, and ending
    // well here would read as a writer that was never killed.
    if std::io::stdin().read_line(&mut line).unwrap() == 0 {
        std::process::exit(3);
    }
}

fn spawn(dir: &std::path::Path) -> (Child, BufReader<std::process::ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--nocapture", "--test-threads=1"])
        .env(DIR, dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while line.trim() != "holding" {
        line.clear();
        assert_ne!(
            out.read_line(&mut line).unwrap(),
            0,
            "the child ended before holding the store"
        );
    }
    (child, out)
}

fn urls(d: &std::path::Path) -> Vec<String> {
    Scan::open(d, Limits::default())
        .unwrap()
        .pages()
        .unwrap()
        .iter()
        .map(|p| p.url.clone())
        .collect()
}

#[test]
fn another_process_holding_the_store_is_a_busy_writer_and_a_reader_sees_its_commits_only() {
    let d = dir();
    let (mut child, _out) = spawn(&d);
    assert_eq!(
        Writer::open(&d, &Settings::default()).err(),
        Some(Error::WriterBusy)
    );
    assert_eq!(urls(&d), ["from-child"]);
    // Let it end by itself: the lock goes with it.
    child.stdin.take().unwrap().write_all(b"go\n").unwrap();
    assert!(child.wait().unwrap().success());
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(page("from-parent", &["after"])).unwrap();
    w.commit().unwrap();
    assert_eq!(urls(&d), ["from-child", "from-parent"]);
}

#[test]
fn a_writer_killed_frees_the_store_and_leaves_what_it_committed() {
    let d = dir();
    let (mut child, _out) = spawn(&d);
    assert_eq!(
        Writer::open(&d, &Settings::default()).err(),
        Some(Error::WriterBusy)
    );
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    let w = Writer::open(&d, &Settings::default()).unwrap();
    drop(w);
    assert_eq!(urls(&d), ["from-child"]);
}
