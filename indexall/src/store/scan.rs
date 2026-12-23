use super::{FILE, Page, Passage, format};
use crate::{Accents, Error, Limits, Match, Query, Settings, rank};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// A passage found, with the page it is from and its score in billionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found<'a> {
    pub page: &'a Page,
    pub passage: &'a Passage,
    pub score: u64,
}

/// One committed state of a store, read once: what is committed after does
/// not change it.
pub struct Scan {
    settings: Settings,
    pages: Vec<Page>,
}

impl Scan {
    /// Reads the store's committed state, by its own accent rule.
    pub fn open(dir: &Path, limits: Limits) -> Result<Self, Error> {
        let io = |doing| {
            move |e: std::io::Error| Error::Io {
                doing,
                kind: e.kind(),
            }
        };
        let path = dir.join(FILE);
        let bytes = match fs::metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(Error::NoStore),
            Err(e) => return Err(io("looking at the store")(e)),
            Ok(m) if m.len() > limits.store_bytes as u64 => {
                return Err(Error::StoreTooLarge {
                    limit: limits.store_bytes,
                    bytes: m.len() as usize,
                });
            }
            Ok(_) => fs::read(&path).map_err(io("reading the store"))?,
        };
        let (pages, accents) = format::decode(&bytes, &limits)?;
        Ok(Self {
            settings: Settings { accents, limits },
            pages,
        })
    }

    pub fn accents(&self) -> Accents {
        self.settings.accents
    }

    /// The pages, in the order they were last read.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The best `hits` passages for `text`, best first, by reading every one.
    pub fn search(&self, text: &str, mode: Match, hits: usize) -> Result<Vec<Found<'_>>, Error> {
        let query = Query::parse(text, mode, &self.settings)?;
        let all: Vec<(&Page, &Passage)> = self
            .pages
            .iter()
            .flat_map(|page| page.passages.iter().map(move |p| (page, p)))
            .collect();
        let texts: Vec<&str> = all.iter().map(|(_, p)| p.text.as_str()).collect();
        let ranked = rank(&texts, &query, hits, &self.settings)?;
        let found = |hit: &crate::Hit| Found {
            page: all[hit.passage].0,
            passage: all[hit.passage].1,
            score: hit.score,
        };
        Ok(ranked.iter().map(found).collect())
    }
}
