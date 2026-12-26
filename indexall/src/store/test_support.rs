//! Shared fixtures for the store's internal tests.

use super::{FILE, Page, Passage, Writer};
use crate::Settings;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        self.0
    }

    pub fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

/// A unique test directory, with best-effort removal on drop, including during unwinding.
pub struct TestDir(PathBuf);

impl TestDir {
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

impl Deref for TestDir {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for TestDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        // A panic can leave a child with the directory open; cleanup is best
        // effort.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A directory this call created and nobody else has.
pub fn dir() -> TestDir {
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("indexall-unit-{}-{n}", std::process::id()));
        match std::fs::create_dir(&d) {
            Ok(()) => return TestDir(std::fs::canonicalize(d).unwrap()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{e}"),
        }
    }
}

pub fn page(url: &str, text: &str) -> Page {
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

pub fn committed(d: &Path, pages: &[Page]) -> Vec<u8> {
    let mut w = Writer::open(d, &Settings::default()).unwrap();
    pages.iter().for_each(|p| w.replace(p.clone()).unwrap());
    w.commit().unwrap();
    std::fs::read(d.join(FILE)).unwrap()
}

/// The same pages as a writer of format 1 left them: what a store written
/// before format 2 still holds.
pub fn committed_v1(d: &Path, pages: &[Page]) -> Vec<u8> {
    let live: Vec<&Page> = pages.iter().collect();
    let size = |p: &&Page| super::format::size(p).unwrap();
    let bytes = super::format::HEADER + live.iter().map(size).sum::<usize>();
    let file = super::format::encode(&live, crate::Accents::Fold, bytes).unwrap();
    std::fs::write(d.join(FILE), &file).unwrap();
    file
}
