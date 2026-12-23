use super::{FILE, Page, Passage, format};
use crate::rank::{check_hits, rank_words};
use crate::{Accents, Error, Limits, Match, Query, Settings, words};
use std::collections::HashMap;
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
    /// Each word met, with the number that stands for it. Only looked up,
    /// never walked: its order cannot reach a result.
    known: HashMap<String, u32>,
    /// Each passage's words as numbers, in reading order, read once here
    /// rather than at every query.
    read: Vec<Vec<u32>>,
}

/// A number no word of the store has: a query's word that is nowhere.
const NOWHERE: u32 = u32::MAX;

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
        let (mut known, mut read) = (HashMap::new(), Vec::new());
        for passage in pages.iter().flat_map(|p| &p.passages) {
            let numbered = words(&passage.text, accents).into_iter().map(|w| {
                let next = known.len() as u32;
                *known.entry(w).or_insert(next)
            });
            read.push(numbered.collect());
        }
        let settings = Settings { accents, limits };
        Ok(Self {
            settings,
            pages,
            known,
            read,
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
        check_hits(hits, &self.settings)?;
        let query = Query::parse(text, mode, &self.settings)?;
        let number = |w: &String| self.known.get(w).copied().unwrap_or(NOWHERE);
        let clauses: Vec<Vec<u32>> = query
            .clauses()
            .iter()
            .map(|c| c.iter().map(number).collect())
            .collect();
        let ranked = rank_words(&self.read, &clauses, mode == Match::All, hits)?;
        let all: Vec<(&Page, &Passage)> = self
            .pages
            .iter()
            .flat_map(|page| page.passages.iter().map(move |p| (page, p)))
            .collect();
        Ok(ranked
            .iter()
            .map(|hit| Found {
                page: all[hit.passage].0,
                passage: all[hit.passage].1,
                score: hit.score,
            })
            .collect())
    }
}
