use super::v2::Indexed;
use super::whole::Whole;
use super::{Page, Passage, file, format};
use crate::rank::check_hits;
use crate::{Accents, Error, Limits, Match, Query, Settings};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

/// Where a passage was read: its page, without the page's passages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub title: String,
    /// UTC Unix seconds.
    pub retrieved_at: i64,
    /// SHA-256 of the page's bytes, 64 lower-case hexadecimal digits.
    pub page_sha256: String,
}

impl Source {
    pub(crate) fn of(page: &Page) -> Self {
        Self {
            url: page.url.clone(),
            title: page.title.clone(),
            retrieved_at: page.retrieved_at,
            page_sha256: page.page_sha256.clone(),
        }
    }
}

/// A passage found, with the page it is from and its score in billionths.
/// It owns what it shows: a search reads the hits it gives, not the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub page: Source,
    pub passage: Passage,
    pub score: u64,
}

/// What a search gives one result for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Each {
    /// Each distinct text, at the first place it was read.
    Text,
    /// Each passage, the same text as often as the store holds it.
    Passage,
}

/// A passage found, and how many other passages hold the same text, byte
/// for byte: on other pages or further down its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    pub found: Found,
    pub also: usize,
}

/// How a committed state is answered.
enum How {
    /// By its lists, read when a search asks for them.
    Lists(Indexed),
    /// By every passage, read once at opening: a file in format 1.
    Whole(Whole),
}

/// One committed state of a store: what is committed after does not change
/// it. Opening reads the file's header; a search reads what it needs.
pub struct Scan {
    settings: Settings,
    how: How,
}

/// Whether the file says it is in format 2. Anything else is left to the
/// reader of format 1, which says what is wrong with it.
fn lists(file: &mut File) -> bool {
    let mut start = [0_u8; 12];
    file.read_exact(&mut start).is_ok() && start == *b"indexall\x02\0\0\0"
}

/// A file in format 1, read whole from the handle that told its format: a
/// commit between two openings could put another file under the name.
fn whole(mut file: File, limits: &Limits) -> Result<(Accents, How), Error> {
    file.rewind().map_err(file::io("reading the store"))?;
    let bytes = file::all(&file, limits)?;
    let (pages, accents) = format::decode(&bytes, limits)?;
    Ok((accents, How::Whole(Whole::new(pages, accents)?)))
}

impl Scan {
    /// Opens the store's committed state, by its own accent rule: a reader
    /// gives limits and no rule, since the store was written under one and
    /// a query must be read by the same (`accents` says which).
    pub fn open(dir: &Path, limits: Limits) -> Result<Self, Error> {
        limits.usable()?;
        let mut file = file::open(dir)?.ok_or(Error::NoStore)?;
        let (accents, how) = match lists(&mut file) {
            true => {
                let index = Indexed::open(file, limits)?;
                (index.head.accents, How::Lists(index))
            }
            false => whole(file, &limits)?,
        };
        let settings = Settings { accents, limits };
        Ok(Self { settings, how })
    }

    pub fn accents(&self) -> Accents {
        self.settings.accents
    }

    /// How many pages and how many passages the store holds.
    pub fn counts(&self) -> (usize, usize) {
        match &self.how {
            How::Lists(index) => (index.head.pages as usize, index.head.passages as usize),
            How::Whole(whole) => (whole.pages().len(), whole.passages()),
        }
    }

    /// Every page, in the order they were last read. This reads the whole
    /// store, which a search does not.
    pub fn pages(&self) -> Result<Vec<Page>, Error> {
        match &self.how {
            How::Lists(index) => index.pages(),
            How::Whole(whole) => Ok(whole.pages().to_vec()),
        }
    }

    /// Checks the whole file, which opening does not: that not a byte
    /// differs from what was written, and that its lists say what its texts
    /// do. This reads the whole store. A file in format 1 was read and
    /// checked whole when it was opened.
    pub fn verify(&self) -> Result<(), Error> {
        match &self.how {
            How::Lists(index) => index.verify(),
            How::Whole(_) => Ok(()),
        }
    }

    /// The best `hits` passages for `text`, best first.
    pub fn search(&self, text: &str, mode: Match, hits: usize) -> Result<Vec<Found>, Error> {
        let counted = self.search_texts(text, mode, hits, Each::Passage)?;
        Ok(counted.into_iter().map(|c| c.found).collect())
    }

    /// The best `hits` for `text`, best first: passages, or distinct texts.
    /// The scores are the same either way, since every passage weighs in
    /// them; a text's passages have one score, so its first place is its
    /// best.
    pub fn search_texts(
        &self,
        text: &str,
        mode: Match,
        hits: usize,
        each: Each,
    ) -> Result<Vec<Counted>, Error> {
        // The query's limits are checked before anything else, the number
        // of hits asked included (docs/SPEC.md, "A query").
        let query = Query::parse(text, mode, &self.settings)?;
        check_hits(hits, &self.settings)?;
        let (clauses, all) = (query.clauses(), mode == Match::All);
        match &self.how {
            How::Lists(index) => index.counted(&index.search(clauses, all, hits, each)?),
            How::Whole(whole) => {
                let (limit, work) = (self.settings.limits.work, whole.work());
                if work > limit {
                    return Err(Error::TooMuchWork { limit, work });
                }
                Ok(whole.counted(&whole.search(clauses, all, hits, each)?))
            }
        }
    }
}
