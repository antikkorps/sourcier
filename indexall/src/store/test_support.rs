//! Shared fixtures for the store's internal tests.

use super::{FILE, Page, Passage, Writer};
use crate::Settings;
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

/// A directory this call created and nobody else has.
pub fn dir() -> PathBuf {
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
