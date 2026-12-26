//! Keeps passages and ranks them for a query of words. The rules are in
//! `docs/SPEC.md`, stage 4c: what a word is, what a query is, the score and
//! its order. Nothing here depends on anything but the standard library.
#![forbid(unsafe_code)]
// The readme's example is compiled and run with the tests.
#![doc = include_str!("../README.md")]

// The rules name a version of Unicode: what a word is must not change with
// the toolchain. A build with another version stops here, not in a test.
const _: () = assert!(
    matches!(char::UNICODE_VERSION, (17, 0, 0)),
    "indexall's rules name Unicode 17.0.0"
);

mod error;
mod fold;
mod ln;
mod query;
mod rank;
mod score;
mod store;
mod words;

pub use error::Error;
pub use ln::ln_billionths;
pub use query::{Match, Query};
pub use rank::{Hit, rank};
pub use store::{Counted, Each, Found, Page, Passage, Scan, Source, Writer};
pub use words::{Accents, words};

/// What a caller allows. Going over one is an error, never a silent cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub query_bytes: usize,
    pub query_words: usize,
    pub hits: usize,
    pub passage_bytes: usize,
    pub passages: usize,
    pub url_bytes: usize,
    pub title_bytes: usize,
    /// The size of the store's file.
    pub store_bytes: usize,
    /// What a search may read of the store's lists (docs/SPEC.md, "The
    /// time rule"): over it, a search is refused before it reads them.
    pub work: usize,
}

impl Limits {
    /// Refuses a limit of zero that nothing could pass: with `hits: 0` every
    /// search would fail for a reason that is not the search's. A title
    /// may be empty, so its limit may be zero; the store's size has a check
    /// of its own.
    pub(crate) fn usable(&self) -> Result<(), Error> {
        let limits = [
            ("query_bytes", self.query_bytes),
            ("query_words", self.query_words),
            ("hits", self.hits),
            ("passage_bytes", self.passage_bytes),
            ("passages", self.passages),
            ("url_bytes", self.url_bytes),
            ("work", self.work),
        ];
        match limits.iter().find(|(_, limit)| *limit == 0) {
            Some((name, _)) => Err(Error::InvalidLimit(name)),
            None => Ok(()),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            query_bytes: 1024,
            query_words: 32,
            hits: 100,
            passage_bytes: 240,
            passages: 100_000,
            url_bytes: 8192,
            title_bytes: 65_536,
            store_bytes: 128 << 20,
            work: 10_000_000,
        }
    }
}

/// The rules a store reads its passages and its queries by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    pub accents: Accents,
    pub limits: Limits,
}
