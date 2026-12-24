//! The arguments of `find`: a query, a store, and what to read first.
use super::Find;
use crate::args::{self, Args, Usage};
use indexall::{Each, Match};
use sourcier::FetchLimits;
use std::{ffi::OsString, path::PathBuf, time::Duration};

pub enum Command {
    Page(Args),
    Find(Box<Find>),
}

/// `indexall`'s own bound on what one query may return.
const HITS: usize = 100;

pub fn command(args: impl Iterator<Item = OsString>) -> Usage<Command> {
    let all: Vec<OsString> = args.collect();
    if all.first().is_some_and(|c| c == "find") {
        return find(all.into_iter().skip(1)).map(|f| Command::Find(Box::new(f)));
    }
    args::parse(all.into_iter()).map(Command::Page)
}

fn text(o: &mut args::Options, key: &str) -> Usage<Option<String>> {
    match o.remove(key) {
        Some(value) if value.is_empty() => Err(format!("{key} must be nonempty")),
        other => Ok(other),
    }
}

/// Which passages match, and whether a text comes once or at each place.
fn shape(o: &mut args::Options) -> Usage<(Match, Each)> {
    let mode = match o.remove("--match").as_deref() {
        None | Some("any") => Match::Any,
        Some("all") => Match::All,
        _ => return Err("--match must be any or all".into()),
    };
    let each = match o.remove("--same-text").as_deref() {
        None | Some("one") => Each::Text,
        Some("all") => Each::Passage,
        _ => return Err("--same-text must be one or all".into()),
    };
    Ok((mode, each))
}

fn hits(o: &mut args::Options) -> Usage<usize> {
    match args::number(o, "--hits", 10, 1)? {
        hits if hits > HITS => Err(format!("--hits must be an integer from 1 to {HITS}")),
        hits => Ok(hits),
    }
}

/// What is read before the question: a site or a folder, not both.
fn origins(o: &mut args::Options) -> Usage<(Option<String>, Option<PathBuf>)> {
    match (text(o, "--from")?, text(o, "--from-folder")?) {
        (Some(_), Some(_)) => Err("--from and --from-folder cannot be given together".into()),
        (from, folder) => Ok((from, folder.map(Into::into))),
    }
}

fn find(rest: impl Iterator<Item = OsString>) -> Usage<Find> {
    let (operand, mut o) = args::collect("find", rest)?;
    let extract = args::limits(&mut o)?;
    let time = args::time(&mut o)?;
    let mut limits = FetchLimits::new(extract, 5);
    let timeout = args::network(&mut o, &mut limits)?;
    let (mode, each) = shape(&mut o)?;
    let hits = hits(&mut o)?;
    let (from, folder) = origins(&mut o)?;
    Ok(Find {
        query: operand
            .into_string()
            .map_err(|_| "find requires a UTF-8 query")?,
        store: text(&mut o, "--store")?
            .ok_or("find requires --store")?
            .into(),
        from,
        folder,
        bounded: o.contains_key("--pages"),
        pages: args::number(&mut o, "--pages", 20, 1)?,
        hits,
        mode,
        each,
        time,
        limits,
        timeout,
        budget: Duration::from_secs(args::number(&mut o, "--budget-seconds", 120, 1)? as u64),
    })
}
