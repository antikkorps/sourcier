use crate::score::{idf, part};
use crate::{Error, Match, Query, Settings, words};

/// A passage that matches, by its place in what was given, with its score in billionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub passage: usize,
    pub score: u64,
}

/// How many times a phrase occurs in a passage's words; overlapping
/// occurrences each count.
fn occurrences<T: PartialEq>(found: &[T], phrase: &[T]) -> u64 {
    found.windows(phrase.len()).filter(|w| *w == phrase).count() as u64
}

/// The clauses of one word, sorted, each with its place among the clauses:
/// a passage's word is then looked up once, whatever the query's length.
fn singles<T: Ord>(clauses: &[Vec<T>]) -> Vec<(&T, usize)> {
    let mut found = Vec::new();
    for (i, clause) in clauses.iter().enumerate() {
        if let [word] = clause.as_slice() {
            found.push((word, i));
        }
    }
    found.sort();
    found
}

/// A passage's number of words and, per clause, its occurrences.
fn tally<T: Ord>(found: &[T], clauses: &[Vec<T>], singles: &[(&T, usize)]) -> (u64, Vec<u64>) {
    let mut counts = vec![0; clauses.len()];
    for word in found {
        if let Ok(at) = singles.binary_search_by(|(single, _)| (*single).cmp(word)) {
            counts[singles[at].1] += 1;
        }
    }
    for (count, phrase) in counts.iter_mut().zip(clauses).filter(|(_, c)| c.len() > 1) {
        *count = occurrences(found, phrase);
    }
    (found.len() as u64, counts)
}

pub(crate) fn check_hits(hits: usize, settings: &Settings) -> Result<(), Error> {
    match hits == 0 || hits > settings.limits.hits {
        true => Err(Error::HitsOutOfRange {
            limit: settings.limits.hits,
            asked: hits,
        }),
        false => Ok(()),
    }
}

fn check(passages: &[&str], hits: usize, settings: &Settings) -> Result<(), Error> {
    let limits = settings.limits;
    check_hits(hits, settings)?;
    if passages.len() > limits.passages {
        return Err(Error::TooManyPassages {
            limit: limits.passages,
            passages: passages.len(),
        });
    }
    match passages.iter().position(|p| p.len() > limits.passage_bytes) {
        Some(i) => Err(Error::PassageTooLong {
            limit: limits.passage_bytes,
            bytes: passages[i].len(),
            passage: i,
        }),
        None => Ok(()),
    }
}

/// Puts a hit among the best kept. Passages come in reading order, so at
/// equal scores the one already kept stays ahead, and the last is dropped:
/// both keys are compared before anything is dropped.
fn keep(best: &mut Vec<Hit>, hit: Hit, hits: usize) {
    let at = best.partition_point(|kept| kept.score >= hit.score);
    if at < hits {
        best.insert(at, hit);
        best.truncate(hits);
    }
}

/// Each clause's weight: the fewer passages hold it, the more it counts.
fn weights(tallies: &[(u64, Vec<u64>)], clauses: usize) -> Result<Vec<u64>, Error> {
    let weight = |clause: usize| {
        let holding = tallies.iter().filter(|t| t.1[clause] > 0).count() as u64;
        idf(tallies.len() as u64, holding)
    };
    (0..clauses).map(weight).collect()
}

/// A passage's score, or nothing when it does not match: the sum of the
/// parts of the clauses it holds.
fn score(
    tally: &(u64, Vec<u64>),
    weights: &[u64],
    (all, longer): (bool, bool),
    total: u64,
    passages: u64,
) -> Result<Option<u64>, Error> {
    let (len, counts) = tally;
    let held = counts.iter().filter(|&&f| f > 0).count();
    if held == 0 || (all && held < counts.len()) {
        return Ok(None);
    }
    let mut sum = 0_u64;
    for (f, weight) in counts.iter().zip(weights).filter(|(f, _)| **f > 0) {
        let part = part(*weight, *f, *len, total, passages, longer)?;
        sum = sum.checked_add(part).ok_or(Error::Overflow)?;
    }
    Ok(Some(sum))
}

/// The best `hits` among passages already read as words, whatever a word
/// is made of: text, or a number standing for it. Every passage weighs in
/// the scores; only those `shown` can be kept, and those `longer` are
/// scored one mean passage longer (crate::store, a page's labels).
pub(crate) fn rank_words<T: Ord>(
    passages: &[Vec<T>],
    clauses: &[Vec<T>],
    all: bool,
    hits: usize,
    (shown, longer): (impl Fn(usize) -> bool, impl Fn(usize) -> bool),
) -> Result<Vec<Hit>, Error> {
    let singles = singles(clauses);
    let tallies: Vec<_> = passages
        .iter()
        .map(|p| tally(p, clauses, &singles))
        .collect();
    let total = tallies.iter().map(|t| t.0).sum::<u64>();
    let weights = weights(&tallies, clauses.len())?;
    let mut best = Vec::new();
    for (passage, tally) in tallies.iter().enumerate().filter(|(i, _)| shown(*i)) {
        let how = (all, longer(passage));
        if let Some(score) = score(tally, &weights, how, total, tallies.len() as u64)? {
            keep(&mut best, Hit { passage, score }, hits);
        }
    }
    Ok(best)
}

/// The best `hits` passages for `query`, best first, by reading every one
/// (docs/SPEC.md, "The score" and "Order").
pub fn rank(
    passages: &[&str],
    query: &Query,
    hits: usize,
    settings: &Settings,
) -> Result<Vec<Hit>, Error> {
    query.fits(settings)?;
    check(passages, hits, settings)?;
    let read: Vec<_> = passages
        .iter()
        .map(|p| words(p, settings.accents))
        .collect();
    rank_words(
        &read,
        &query.clauses,
        query.mode == Match::All,
        hits,
        (|_| true, |_| false),
    )
}
