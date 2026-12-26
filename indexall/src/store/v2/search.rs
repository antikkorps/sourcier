//! A search through the lists: the passages that hold the query's words are
//! read, the others are not. The scores are the scan's, to the billionth:
//! the same counts go into the same whole-number formula.

use super::num::Short;
use super::open::{Indexed, Word};
use crate::rank::keep;
use crate::score::{idf, part};
use crate::store::Each;
use crate::{Error, Hit};

/// The passages that hold a clause, in reading order, each with how often.
type Held = Vec<(u32, u32)>;

/// A word's passages and, one after the other, its places in each.
struct Placed {
    held: Held,
    at: Vec<u32>,
    /// The next passage to look at, and where its places start.
    next: usize,
    from: usize,
}

impl Placed {
    /// The word's places in `passage`. Asked in rising order of passage.
    fn of(&mut self, passage: u32) -> &[u32] {
        while self.held.get(self.next).is_some_and(|h| h.0 < passage) {
            self.from += self.held[self.next].1 as usize;
            self.next += 1;
        }
        match self.held.get(self.next) {
            Some((p, f)) if *p == passage => &self.at[self.from..self.from + *f as usize],
            _ => &[],
        }
    }
}

impl Indexed {
    fn held_by(&self, word: &Word) -> Result<Held, Error> {
        let bytes = self.lists(word, false)?;
        let mut left = Short(&bytes);
        let (mut held, mut passage) = (Vec::with_capacity(word.holding as usize), 0_u32);
        for k in 0..word.holding {
            let (step, f) = (left.next()?, left.next()?);
            if (k > 0 && step == 0) || f == 0 {
                return Err(Error::Corrupt("a list holds a passage twice or not at all"));
            }
            passage = passage.saturating_add(step);
            held.push((passage, f));
        }
        match left.0.is_empty() {
            true => Ok(held),
            false => Err(Error::Corrupt("a list does not end where its content does")),
        }
    }

    fn placed(&self, word: &Word) -> Result<Placed, Error> {
        let held = self.held_by(word)?;
        let bytes = self.lists(word, true)?;
        let (mut left, mut at) = (Short(&bytes), Vec::with_capacity(bytes.len()));
        for (_, f) in &held {
            let mut place = 0_u32;
            for _ in 0..*f {
                let step = left.next()?;
                place = place.saturating_add(step);
                at.push(place);
            }
        }
        match left.0.is_empty() {
            true => Ok(Placed {
                held,
                at,
                next: 0,
                from: 0,
            }),
            false => Err(Error::Corrupt("a list does not end where its content does")),
        }
    }

    /// The passages that hold these words in a row, each with how often:
    /// overlapping occurrences each count, as in the scan.
    fn phrase(&self, words: &[String]) -> Result<Held, Error> {
        let mut lists = Vec::with_capacity(words.len());
        for word in words {
            match self.find(word)? {
                Some(row) => lists.push(self.placed(&row)?),
                None => return Ok(Vec::new()),
            }
        }
        let (first, rest) = lists.split_first_mut().expect("a clause has a word");
        let (mut found, mut from) = (Vec::new(), 0);
        for (passage, f) in &first.held {
            let starts = &first.at[from..from + *f as usize];
            from += *f as usize;
            let mut follows = |start: &&u32| {
                let next = |(k, list): (usize, &mut Placed)| {
                    let wanted = start.checked_add(k as u32 + 1);
                    wanted.is_some_and(|w| list.of(*passage).binary_search(&w).is_ok())
                };
                rest.iter_mut().enumerate().all(next)
            };
            match starts.iter().filter(|s| follows(s)).count() as u32 {
                0 => {}
                times => found.push((*passage, times)),
            }
        }
        Ok(found)
    }

    fn clause(&self, clause: &[String]) -> Result<Held, Error> {
        match clause {
            [word] => match self.find(word)? {
                Some(row) => self.held_by(&row),
                None => Ok(Vec::new()),
            },
            words => self.phrase(words),
        }
    }

    /// One passage's score from the clauses it holds, or nothing when it is
    /// not to be shown.
    fn score(
        &self,
        group: &[(u32, usize, u64)],
        weights: &[u64],
        all: bool,
        each: Each,
    ) -> Result<Option<u64>, Error> {
        let passage = group[0].0;
        let shown = each == Each::Passage || self.same(passage)?.0 == passage;
        if !shown || (all && group.len() < weights.len()) {
            return Ok(None);
        }
        let (len, mut sum) = (self.length(passage)?, 0_u64);
        for (_, k, f) in group {
            // Counts no writer gives, and with them a score that divides by
            // nothing: a word more often than the passage has words, or a
            // passage longer than all of them together.
            if *f > len || len > self.head.total {
                return Err(Error::Corrupt("a passage's counts cannot be"));
            }
            let part = part(weights[*k], *f, len, self.head.total, self.head.passages)?;
            sum = sum.checked_add(part).ok_or(Error::Overflow)?;
        }
        Ok(Some(sum))
    }

    /// The best `hits` passages for these clauses, best first, by their
    /// place in the store.
    pub(crate) fn search(
        &self,
        clauses: &[Vec<String>],
        all: bool,
        hits: usize,
        each: Each,
    ) -> Result<Vec<Hit>, Error> {
        let (mut held, mut weights) = (Vec::new(), Vec::new());
        for (k, clause) in clauses.iter().enumerate() {
            let list = self.clause(clause)?;
            weights.push(idf(self.head.passages, list.len() as u64)?);
            held.extend(list.into_iter().map(|(p, f)| (p, k, u64::from(f))));
        }
        // By passage, then by clause: a passage's clauses come together and
        // passages in reading order, so that ties fall as in the scan.
        held.sort_unstable();
        let mut best = Vec::new();
        for group in held.chunk_by(|a, b| a.0 == b.0) {
            if let Some(score) = self.score(group, &weights, all, each)? {
                let passage = group[0].0 as usize;
                keep(&mut best, Hit { passage, score }, hits);
            }
        }
        Ok(best)
    }
}
