use crate::{Error, Settings, words};

/// Which passages a query keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Match {
    /// A passage holding at least one clause: what a whole question needs.
    #[default]
    Any,
    /// A passage holding every clause.
    All,
}

/// A query read once: its clauses, each a word or the words of a phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub(crate) clauses: Vec<Vec<String>>,
    pub(crate) mode: Match,
}

impl Query {
    /// Reads `text` by the store's rules (docs/SPEC.md, "A query").
    pub fn parse(text: &str, mode: Match, settings: &Settings) -> Result<Self, Error> {
        let limits = settings.limits;
        if text.len() > limits.query_bytes {
            return Err(Error::QueryTooLong {
                limit: limits.query_bytes,
                bytes: text.len(),
            });
        }
        if text.matches('"').count() % 2 == 1 {
            return Err(Error::UnmatchedQuote);
        }
        let (mut clauses, mut count) = (Vec::new(), 0);
        // Between two quotes, every other piece is a phrase.
        for (i, piece) in text.split('"').enumerate() {
            let found = words(piece, settings.accents);
            count += found.len();
            if i % 2 == 0 {
                found.into_iter().for_each(|w| add(&mut clauses, vec![w]));
            } else if found.is_empty() {
                return Err(Error::EmptyPhrase);
            } else {
                add(&mut clauses, found);
            }
        }
        check(count, limits.query_words)?;
        Ok(Self { clauses, mode })
    }

    /// The clauses, in the order first written.
    pub fn clauses(&self) -> &[Vec<String>] {
        &self.clauses
    }
}

/// A clause written twice counts once.
fn add(clauses: &mut Vec<Vec<String>>, clause: Vec<String>) {
    if !clauses.contains(&clause) {
        clauses.push(clause);
    }
}

/// The words are counted as written, before clauses are merged.
fn check(words: usize, limit: usize) -> Result<(), Error> {
    match words {
        0 => Err(Error::NoWords),
        n if n > limit => Err(Error::TooManyWords { limit, words: n }),
        _ => Ok(()),
    }
}
