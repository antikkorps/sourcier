//! A store read whole and searched by reading every passage: how a file in
//! format 1 is answered, and what the lists of format 2 are compared with.

use super::{Counted, Each, Found, Page, Source};
use crate::rank::rank_words;
use crate::{Accents, Error, Hit, words};
use std::collections::HashMap;

pub(crate) struct Whole {
    pages: Vec<Page>,
    /// Each word met, with the number that stands for it. Only looked up,
    /// never walked: its order cannot reach a result.
    known: HashMap<String, u32>,
    /// Each passage's words as numbers, in reading order, read once here
    /// rather than at every query.
    read: Vec<Vec<u32>>,
    /// Per passage, the first passage with its text and how many hold it.
    same: Vec<(u32, u32)>,
}

/// A number no word of the store has: a query's word that is nowhere.
const NOWHERE: u32 = u32::MAX;

impl Whole {
    pub(crate) fn new(pages: Vec<Page>, accents: Accents) -> Result<Self, Error> {
        let (mut known, mut read) = (HashMap::new(), Vec::new());
        for passage in pages.iter().flat_map(|p| &p.passages) {
            let numbered = words(&passage.text, accents).into_iter().map(|w| {
                let next = known.len() as u32;
                *known.entry(w).or_insert(next)
            });
            read.push(numbered.collect());
        }
        let same = same(&pages)?;
        Ok(Self {
            pages,
            known,
            read,
            same,
        })
    }

    pub(crate) fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub(crate) fn passages(&self) -> usize {
        self.read.len()
    }

    /// What a search costs here, whatever it asks: every word of every
    /// passage is read.
    pub(crate) fn work(&self) -> usize {
        self.read.iter().map(Vec::len).sum()
    }

    /// The best `hits` passages for these clauses, by reading every one.
    pub(crate) fn search(
        &self,
        clauses: &[Vec<String>],
        all: bool,
        hits: usize,
        each: Each,
    ) -> Result<Vec<Hit>, Error> {
        let number = |w: &String| self.known.get(w).copied().unwrap_or(NOWHERE);
        let numbers = |c: &Vec<String>| c.iter().map(number).collect();
        let clauses: Vec<Vec<u32>> = clauses.iter().map(numbers).collect();
        let shown = |i: usize| each == Each::Passage || self.same[i].0 as usize == i;
        rank_words(&self.read, &clauses, all, hits, shown)
    }

    /// What each hit shows.
    pub(crate) fn counted(&self, hits: &[Hit]) -> Vec<Counted> {
        let pages = self.pages.iter();
        let all: Vec<_> = pages
            .flat_map(|page| page.passages.iter().map(move |p| (page, p)))
            .collect();
        let counted = |hit: &Hit| Counted {
            found: Found {
                page: Source::of(all[hit.passage].0),
                passage: all[hit.passage].1.clone(),
                score: hit.score,
            },
            also: self.same[hit.passage].1 as usize - 1,
        };
        hits.iter().map(counted).collect()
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
