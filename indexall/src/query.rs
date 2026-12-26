use crate::{Accents, Error, Limits, Settings, words};

/// Which passages a query keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Match {
    /// A passage holding at least one clause: what a whole question needs.
    #[default]
    Any,
    /// A passage holding every clause.
    All,
}

/// A query read once: its clauses, each a word or the words of a phrase,
/// with the rules it was read by, so that it is not ranked under others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub(crate) clauses: Vec<Vec<String>>,
    pub(crate) mode: Match,
    accents: Accents,
    bytes: usize,
    words: usize,
}

/// A query's size against the limits, before anything else is looked at.
fn sized(bytes: usize, words: usize, limits: &Limits) -> Result<(), Error> {
    if bytes > limits.query_bytes {
        return Err(Error::QueryTooLong {
            limit: limits.query_bytes,
            bytes,
        });
    }
    if words > limits.query_words {
        return Err(Error::TooManyWords {
            limit: limits.query_words,
            words,
        });
    }
    Ok(())
}

impl Query {
    /// Reads `text` by the store's rules (docs/SPEC.md, "A query").
    pub fn parse(text: &str, mode: Match, settings: &Settings) -> Result<Self, Error> {
        let accents = settings.accents;
        if text.len() > settings.limits.query_bytes {
            return Err(Error::QueryTooLong {
                limit: settings.limits.query_bytes,
                bytes: text.len(),
            });
        }
        // Every word written is counted, in one pass, before a clause is
        // built: a query over the limit costs no more than its length.
        let pieces: Vec<Vec<String>> = text.split('"').map(|p| words(p, accents)).collect();
        let count = pieces.iter().map(Vec::len).sum();
        sized(text.len(), count, &settings.limits)?;
        let clauses = clauses(pieces)?;
        Ok(Self {
            clauses,
            mode,
            accents,
            bytes: text.len(),
            words: count,
        })
    }

    /// The clauses, in the order first written.
    pub fn clauses(&self) -> &[Vec<String>] {
        &self.clauses
    }

    /// Whether these rules are the ones the query was read by, and its size
    /// within their limits: a query is not ranked under other rules.
    pub(crate) fn fits(&self, settings: &Settings) -> Result<(), Error> {
        // The limits first, as when it was read (docs/SPEC.md, "A query"):
        // a query over one is that limit's error, whatever else is wrong.
        sized(self.bytes, self.words, &settings.limits)?;
        match self.accents == settings.accents {
            true => Ok(()),
            false => Err(Error::RulesDiffer),
        }
    }
}

/// The clauses of a query cut at its quotes: between two quotes, every
/// other piece is a phrase.
fn clauses(pieces: Vec<Vec<String>>) -> Result<Vec<Vec<String>>, Error> {
    if pieces.len().is_multiple_of(2) {
        return Err(Error::UnmatchedQuote);
    }
    let mut clauses = Vec::new();
    for (i, found) in pieces.into_iter().enumerate() {
        if i.is_multiple_of(2) {
            found.into_iter().for_each(|w| add(&mut clauses, vec![w]));
        } else if found.is_empty() {
            return Err(Error::EmptyPhrase);
        } else {
            add(&mut clauses, found);
        }
    }
    match clauses.is_empty() {
        true => Err(Error::NoWords),
        false => Ok(clauses),
    }
}

/// A clause written twice counts once.
fn add(clauses: &mut Vec<Vec<String>>, clause: Vec<String>) {
    if !clauses.contains(&clause) {
        clauses.push(clause);
    }
}
