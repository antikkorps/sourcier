mod labels;
use super::{Page, Passage, file, format};
use crate::rank::{check_hits, rank_words};
use crate::{Accents, Error, Hit, Limits, Match, Query, Settings, words};
use std::collections::HashMap;
use std::path::Path;

/// A passage found, with the page it is from and its score in billionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found<'a> {
    pub page: &'a Page,
    pub passage: &'a Passage,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted<'a> {
    pub found: Found<'a>,
    pub also: usize,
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
    /// Per passage, the first passage with its text and how many hold it.
    marked: Vec<bool>,
    same: Vec<(u32, u32)>,
}

/// A number no word of the store has: a query's word that is nowhere.
const NOWHERE: u32 = u32::MAX;

impl Scan {
    /// Reads the store's committed state, by its own accent rule.
    pub fn open(dir: &Path, limits: Limits) -> Result<Self, Error> {
        let bytes = file::read(dir, &limits)?.ok_or(Error::NoStore)?;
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
        let same = same(&pages)?;
        Ok(Self {
            settings,
            pages,
            known,
            read,
            marked: Vec::new(),
            same,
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
        let counted = self.search_texts(text, mode, hits, Each::Passage)?;
        Ok(counted.iter().map(|c| c.found).collect())
    }

    /// The best `hits` for `text`, best first: passages, or distinct texts.
    /// The scores are the same either way, since every passage is read; a
    /// text's passages have one score, so its first place is its best.
    pub fn search_texts(
        &self,
        text: &str,
        mode: Match,
        hits: usize,
        each: Each,
    ) -> Result<Vec<Counted<'_>>, Error> {
        check_hits(hits, &self.settings)?;
        let query = Query::parse(text, mode, &self.settings)?;
        let number = |w: &String| self.known.get(w).copied().unwrap_or(NOWHERE);
        let numbers = |c: &Vec<String>| c.iter().map(number).collect();
        let clauses: Vec<Vec<u32>> = query.clauses().iter().map(numbers).collect();
        let shown = |i: usize| each == Each::Passage || self.same[i].0 as usize == i;
        let ranked = rank_words(
            &self.read,
            &clauses,
            mode == Match::All,
            hits,
            shown,
            &self.marked,
        )?;
        let pages = self.pages.iter();
        let all: Vec<_> = pages
            .flat_map(|page| page.passages.iter().map(move |p| (page, p)))
            .collect();
        let counted = |hit: &Hit| Counted {
            found: Found {
                page: all[hit.passage].0,
                passage: all[hit.passage].1,
                score: hit.score,
            },
            also: self.same[hit.passage].1 as usize - 1,
        };
        Ok(ranked.iter().map(counted).collect())
    }
}

/// Per passage in reading order, the first passage with the same text and
/// the number of passages that hold it. A store past what these numbers
/// hold is refused, not miscounted.
fn same(pages: &[Page]) -> Result<Vec<(u32, u32)>, Error> {
    let mut first: HashMap<&str, u32> = HashMap::new();
    let mut same: Vec<(u32, u32)> = Vec::new();
    for passage in pages.iter().flat_map(|p| &p.passages) {
        let next = u32::try_from(same.len()).map_err(|_| Error::Overflow)?;
        let at = *first.entry(&passage.text).or_insert(next);
        same.push((at, 0));
        same[at as usize].1 += 1;
    }
    for i in 0..same.len() {
        same[i].1 = same[same[i].0 as usize].1;
    }
    Ok(same)
}
