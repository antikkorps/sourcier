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
    /// A limit of zero that nothing could pass, by its field's name.
    InvalidLimit(&'static str),
    /// A logarithm of `p / 0`: no ratio at all, so not one "under one".
    RatioByZero,
    Overflow,
    /// A page that cannot be kept, with what is wrong with it.
    InvalidPage(&'static str),
    UrlTooLong {
        limit: usize,
        bytes: usize,
    },
    TitleTooLong {
        limit: usize,
        bytes: usize,
    },
    StoreTooLarge {
        limit: usize,
        bytes: usize,
    },
    /// A search would read more of the store's lists than the caller
    /// allows: refused before it reads them.
    TooMuchWork {
        limit: usize,
        work: usize,
    },
    /// Another writer holds the store.
    WriterBusy,
    /// Nothing was ever committed there.
    NoStore,
    /// The file is not one this code wrote, or is cut.
    Corrupt(&'static str),
    UnsupportedFormat {
        found: u32,
    },
    /// Written with other rules for what a word is.
    UnicodeVersion {
        stored: (u8, u8, u8),
    },
    /// The store folds accents and the caller asked to keep them, or the reverse.
    AccentsDiffer,
    Io {
        doing: &'static str,
        kind: std::io::ErrorKind,
    },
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
                write!(f, "{passages} passages, over the limit of {limit}")
            }
            RulesDiffer => {
                f.write_str("the query was read under another accent rule than the passages")
            }
            RatioUnderOne => f.write_str("a logarithm was asked of a ratio under one"),
            RatioByZero => f.write_str("a logarithm was asked of a ratio over zero"),
            InvalidLimit(name) => {
                write!(f, "the limit {name} is zero: nothing would pass it")
            }
            Overflow => f.write_str("a count is too large to score"),
            other => other.fmt_store(f),
        }
    }
}

impl Error {
    fn fmt_store(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Error::*;
        match self {
            InvalidPage(why) => write!(f, "the page cannot be kept: {why}"),
            UrlTooLong { limit, bytes } => {
                write!(
                    f,
                    "the URL is {bytes} bytes long, over the limit of {limit}"
                )
            }
            TitleTooLong { limit, bytes } => {
                write!(
                    f,
                    "the title is {bytes} bytes long, over the limit of {limit}"
                )
            }
            StoreTooLarge { limit, bytes } => {
                write!(
                    f,
                    "the store would take {bytes} bytes, over the limit of {limit}"
                )
            }
            TooMuchWork { limit, work } => write!(
                f,
                "the search's work would be {work}, over the limit of {limit}"
            ),
            WriterBusy => f.write_str("another writer holds the store"),
            NoStore => f.write_str("nothing was ever committed to this store"),
            Corrupt(why) => write!(f, "the store's file cannot be read: {why}"),
            UnsupportedFormat { found } => write!(f, "the store's format {found} is not known"),
            UnicodeVersion { stored: (a, b, c) } => {
                write!(
                    f,
                    "the store was written with Unicode {a}.{b}.{c}, not this build's"
                )
            }
            AccentsDiffer => f.write_str("the store was created with the other accent setting"),
            Io { doing, kind } => write!(f, "{doing} failed: {kind}"),
            _ => f.write_str("an error"),
        }
    }
}

impl std::error::Error for Error {}
