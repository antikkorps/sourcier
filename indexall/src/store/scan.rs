use super::{Page, Passage, file, format, labels};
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
    index: Index,
    /// Per passage, whether it only names its page; empty unless asked.
    labels: Vec<bool>,
}

/// A number no word of the store has: a query's word that is nowhere.
const NOWHERE: u32 = u32::MAX;

/// What a store's passages are read into, once.
pub(crate) struct Index {
    /// Each word met, with the number that stands for it. Only looked up,
    /// never walked: its order cannot reach a result.
    known: HashMap<String, u32>,
    /// Each passage's words as numbers, in reading order, read once here
    /// rather than at every query.
    pub read: Vec<Vec<u32>>,
    /// Per passage, the first passage with its text and how many hold it.
    pub same: Vec<(u32, u32)>,
    accents: Accents,
}

impl Index {
    /// A text's words as the store numbers them; a word no passage holds
    /// has a number of its own.
    pub(crate) fn numbers(&self, text: &str) -> Vec<u32> {
        let number = |w: String| self.known.get(&w).copied().unwrap_or(NOWHERE);
        words(text, self.accents).into_iter().map(number).collect()
    }
}

pub(crate) fn index(pages: &[Page], accents: Accents) -> Result<Index, Error> {
    let (mut known, mut read) = (HashMap::new(), Vec::new());
    for passage in pages.iter().flat_map(|p| &p.passages) {
        let numbered = words(&passage.text, accents).into_iter().map(|w| {
            let next = known.len() as u32;
            *known.entry(w).or_insert(next)
        });
        read.push(numbered.collect());
    }
    let same = same(pages)?;
    Ok(Index {
        known,
        read,
        same,
        accents,
    })
}

impl Scan {
    /// Reads the store's committed state, by its own accent rule.
    pub fn open(dir: &Path, limits: Limits) -> Result<Self, Error> {
        let bytes = file::read(dir, &limits)?.ok_or(Error::NoStore)?;
        let (pages, accents) = format::decode(&bytes, &limits)?;
        let index = index(&pages, accents)?;
        let settings = Settings { accents, limits };
        Ok(Self {
            settings,
            pages,
            index,
            labels: Vec::new(),
        })
    }

    /// The same scan, whose searches score the passages that only name
    /// their page one mean passage longer: a page's label standing alone,
    /// and a notice that quotes it and comes back on another page of the
    /// site around another label. They are still found. An experiment
    /// (#65): a page is needed to tell them, so [`crate::rank`], which is
    /// given texts alone, has no such thing.
    pub fn demoting_labels(mut self) -> Self {
        let (index, pages) = (&self.index, &self.pages);
        self.labels = labels::marked(pages, &index.read, |t| index.numbers(t), &index.same);
        self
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
        let number = |w: &String| self.index.known.get(w).copied().unwrap_or(NOWHERE);
        let numbers = |c: &Vec<String>| c.iter().map(number).collect();
        let clauses: Vec<Vec<u32>> = query.clauses().iter().map(numbers).collect();
        let shown = |i: usize| each == Each::Passage || self.index.same[i].0 as usize == i;
        let longer = |i: usize| self.labels.get(i).copied().unwrap_or(false);
        let how = (shown, longer);
        let ranked = rank_words(&self.index.read, &clauses, mode == Match::All, hits, how)?;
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
            also: self.index.same[hit.passage].1 as usize - 1,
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
