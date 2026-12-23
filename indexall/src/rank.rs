use crate::score::{idf, part};
use crate::{Error, Match, Query, Settings, words};

/// A passage that matches, by its place in what was given, with its score in billionths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub passage: usize,
    pub score: u64,
}

/// How many times a clause occurs in a passage's words; overlapping
/// occurrences of a phrase each count.
fn occurrences(found: &[String], clause: &[String]) -> u64 {
    found.windows(clause.len()).filter(|w| *w == clause).count() as u64
}

/// A passage's number of words and, per clause, its occurrences.
fn tally(text: &str, query: &Query, settings: &Settings) -> (u64, Vec<u64>) {
    let found = words(text, settings.accents);
    let counts = query
        .clauses
        .iter()
        .map(|c| occurrences(&found, c))
        .collect();
    (found.len() as u64, counts)
}

fn check(passages: &[&str], hits: usize, settings: &Settings) -> Result<(), Error> {
    let limits = settings.limits;
    if hits == 0 || hits > limits.hits {
        return Err(Error::HitsOutOfRange {
            limit: limits.hits,
            asked: hits,
        });
    }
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
    all: bool,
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
        let part = part(*weight, *f, *len, total, passages)?;
        sum = sum.checked_add(part).ok_or(Error::Overflow)?;
    }
    Ok(Some(sum))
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
    let tallies: Vec<_> = passages.iter().map(|p| tally(p, query, settings)).collect();
    let total = tallies.iter().map(|t| t.0).sum::<u64>();
    let weights = weights(&tallies, query.clauses.len())?;
    let all = query.mode == Match::All;
    let mut best = Vec::new();
    for (passage, tally) in tallies.iter().enumerate() {
        if let Some(score) = score(tally, &weights, all, total, tallies.len() as u64)? {
            keep(&mut best, Hit { passage, score }, hits);
        }
    }
    Ok(best)
}
