use std::fmt;

/// What went wrong, with the limit and the size when a limit was passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    QueryTooLong {
        limit: usize,
        bytes: usize,
    },
    TooManyWords {
        limit: usize,
        words: usize,
    },
    UnmatchedQuote,
    EmptyPhrase,
    NoWords,
    HitsOutOfRange {
        limit: usize,
        asked: usize,
    },
    PassageTooLong {
        limit: usize,
        bytes: usize,
        passage: usize,
    },
    TooManyPassages {
        limit: usize,
        passages: usize,
    },
    /// A query read under one accent rule and ranked under the other.
    RulesDiffer,
    RatioUnderOne,
    Overflow,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Error::*;
        match self {
            QueryTooLong { limit, bytes } => {
                write!(
                    f,
                    "the query is {bytes} bytes long, over the limit of {limit}"
                )
            }
            TooManyWords { limit, words } => {
                write!(f, "the query has {words} words, over the limit of {limit}")
            }
            UnmatchedQuote => f.write_str("a quote is opened and never closed"),
            EmptyPhrase => f.write_str("a phrase between quotes holds no word"),
            NoWords => f.write_str("the query holds no word"),
            HitsOutOfRange { limit, asked } => {
                write!(
                    f,
                    "{asked} hits were asked for, between 1 and {limit} are allowed"
                )
            }
            PassageTooLong {
                limit,
                bytes,
                passage,
            } => write!(
                f,
                "passage {passage} is {bytes} bytes long, over the limit of {limit}"
            ),
            TooManyPassages { limit, passages } => {
                write!(
                    f,
                    "{passages} passages, over the limit of {limit} for a scan"
                )
            }
            RulesDiffer => {
                f.write_str("the query was read under another accent rule than the passages")
            }
            RatioUnderOne => f.write_str("a logarithm was asked of a ratio under one"),
            Overflow => f.write_str("a count is too large to score"),
        }
    }
}

impl std::error::Error for Error {}
