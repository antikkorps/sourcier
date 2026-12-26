//! `find`: from a query to passages. Pages are read into a store first when
//! a starting URL is given; then the store, as committed, is asked.
pub mod args;
mod folder;
mod output;
mod read;
#[cfg(test)]
mod tests;
mod walk;

use crate::Failure;
use indexall::{Each, Error, Match, Query, Scan, Settings};
use sourcier::{ExploreTransport, FetchLimits, NetError};
use std::{io::Write, path::PathBuf, time::Duration};

pub struct Find {
    pub query: String,
    pub store: PathBuf,
    pub from: Option<String>,
    pub folder: Option<PathBuf>,
    /// The name the folder's files are kept under; empty without a folder.
    pub name: String,
    pub pages: usize,
    /// Whether `--pages` was given: a folder is read whole unless it was.
    pub bounded: bool,
    pub hits: usize,
    pub mode: Match,
    pub each: Each,
    pub time: Option<i64>,
    pub limits: FetchLimits,
    pub timeout: Duration,
    pub budget: Duration,
}

/// The store keeps what extraction gives: one limit for both, not two.
fn settings(limits: &sourcier::Limits) -> Settings {
    let mut settings = Settings::default();
    settings.limits.passage_bytes = limits.passage;
    settings.limits.url_bytes = limits.url;
    settings
}

/// A limit passed is a refusal of content; anything else is the machine's
/// or the store's own state.
fn store(e: Error) -> Failure {
    use Error::*;
    let code = match e {
        PassageTooLong { .. }
        | TooManyPassages { .. }
        | UrlTooLong { .. }
        | TitleTooLong { .. }
        | StoreTooLarge { .. }
        | TooMuchWork { .. }
        | InvalidPage(_)
        | Overflow => 3,
        _ => 1,
    };
    Failure(code, e.to_string())
}

fn asked(e: Error) -> Failure {
    Failure(2, e.to_string())
}

/// A search reads the store as it goes: what it refuses there is the
/// store's, what it refuses of the query is the caller's.
fn searched(e: Error) -> Failure {
    use Error::*;
    match e {
        PassageTooLong { .. } | UrlTooLong { .. } | TitleTooLong { .. } => store(e),
        TooMuchWork { .. } => store(e),
        Corrupt(_) | Io { .. } => store(e),
        _ => asked(e),
    }
}

pub fn run<T: ExploreTransport<Error = NetError>>(
    f: Find,
    transport: impl FnOnce(Duration) -> T,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), Failure> {
    let settings = settings(&f.limits.extract);
    // A query nobody can answer is refused before a site is asked anything.
    Query::parse(&f.query, f.mode, &settings).map_err(asked)?;
    let time = || f.time.map_or_else(crate::timestamp, Ok);
    if let Some(from) = &f.from {
        read::pages(&f, from, time()?, &settings, &mut transport(f.timeout), err)?;
    }
    if let Some(folder) = &f.folder {
        let start = std::time::Instant::now();
        folder::files(&f, folder, time()?, &settings, &|| start.elapsed(), err)?;
    }
    let scan = Scan::open(&f.store, settings.limits).map_err(store)?;
    // A reading refuses such a store when it takes it; asking alone must too,
    // or the query would be read by one rule and the passages by the other.
    if scan.accents() != settings.accents {
        return Err(store(Error::AccentsDiffer));
    }
    let found = scan
        .search_texts(&f.query, f.mode, f.hits, f.each)
        .map_err(searched)?;
    output::emit(out, &f, &scan, &found).map_err(crate::written)
}
