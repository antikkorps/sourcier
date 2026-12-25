//! The reading that comes before the question: pages from a starting URL,
//! in the order exploration fixed, handed to the store, committed together.
use super::{Find, store};
use crate::Failure;
use indexall::{Page, Passage, Settings, Writer};
use sourcier::{
    Document, End, Event, ExploreOptions, ExploreTransport, Explorer, NetError, Refusal, Report,
    Restriction,
};
use std::{collections::BTreeSet, io::Write};

/// A document's page for the store: every field as extraction gave it.
fn page(doc: &Document) -> Page {
    let passage = |p: &sourcier::Passage| Passage {
        text: p.text.clone(),
        start: p.start as u64,
        end: p.end as u64,
        preformatted: p.preformatted,
    };
    Page {
        url: doc.url.clone(),
        title: doc.title.clone(),
        retrieved_at: doc.retrieved_at,
        page_sha256: doc.page_sha256.clone(),
        passages: doc.passages.iter().map(passage).collect(),
    }
}

/// A document goes in whole, or out when its site said not to index it.
pub(super) fn hand_over(writer: &mut Writer, doc: &Document) -> Result<(), Failure> {
    if doc.no_index {
        return writer.remove(&doc.url).map_err(store);
    }
    writer.replace(page(doc)).map_err(store)
}

/// What a site no longer serves at an address leaves the store with it.
/// `hops` are the addresses the step went through, the last one included;
/// only the one where a page is read now stays. `known` holds the addresses
/// this run already settled: tried is not enough, one that only failed
/// says nothing of those that lead to it.
fn settle(
    writer: &mut Writer,
    known: &mut BTreeSet<String>,
    hops: &[String],
    event: &Event<NetError>,
) {
    use Refusal::{Exploration, Status};
    let kept = match event {
        Event::Page(doc) => Some(&doc.url),
        // Its text is kept under the first address that gave it, which this
        // step cannot have gone through: named so that it could never go out.
        Event::Duplicate { first, .. } => Some(first),
        Event::Failure(e) => match e.reason {
            Status(404 | 410) => None,
            // Leading to an address whose page was read, moved or is gone.
            Exploration(Restriction::Visited) if known.contains(&e.url) => None,
            _ => return,
        },
    };
    for address in hops {
        if Some(address) != kept {
            // An address the store would refuse was never kept: there is
            // nothing to take out, and nothing to report of a hop.
            let _ = writer.remove(address);
        }
        known.insert(address.clone());
    }
}

fn summary(err: &mut impl Write, r: &Report, without_text: usize) {
    let end = match r.end {
        End::Exhausted => "no link left to follow",
        End::Pages => "the page limit was reached",
        End::Time => "the time budget ran out",
        End::Caller => "stopped",
    };
    let _ = writeln!(
        err,
        "sourcier: read {} pages in {} attempts ({} failed, {} repeated, {without_text} without text); {end}.",
        r.documents, r.attempts, r.failures, r.duplicates
    );
}

/// Why a reading that gave no page failed: its first page's reason if one
/// was tried, the starting URL itself if none was.
fn nothing(first: Option<Failure>, r: &Report, from: &str) -> Failure {
    // The report counts a URL with credentials among the malformed ones.
    let secret =
        url::Url::parse(from).is_ok_and(|u| !u.username().is_empty() || u.password().is_some());
    match first {
        Some(failure) => failure,
        // Refused before any attempt: by the rules of fetching, or as no URL.
        None if r.scheme + r.port > 0 => Failure(
            3,
            "--from uses a scheme or a port that is not allowed".into(),
        ),
        None if r.attempts == 0 && secret => {
            Failure(3, "--from contains a username or password".into())
        }
        None if r.attempts == 0 => Failure(2, "--from is not a URL that may be read".into()),
        None => Failure(4, "the time budget ran out before a page was read".into()),
    }
}

pub fn pages<T: ExploreTransport<Error = NetError>>(
    f: &Find,
    from: &str,
    time: i64,
    settings: &Settings,
    t: &mut T,
    err: &mut impl Write,
) -> Result<(), Failure> {
    // The store is taken before any request: a busy one costs a site nothing.
    let mut writer = Writer::open(&f.store, settings).map_err(store)?;
    let options = ExploreOptions::new(f.limits.clone(), f.pages, f.budget);
    let mut x = Explorer::new(&[from], time, options, t)?;
    let (mut first, mut known) = (None, BTreeSet::new());
    let mut without_text = 0;
    // Oldest first, whatever the query: which link is worth following for a
    // question is not decided here.
    loop {
        let oldest = x.pending().next().map(|c| c.id);
        let Some(event) = oldest.and_then(|id| x.step(id)) else {
            break;
        };
        settle(&mut writer, &mut known, x.hops(), &event);
        match event {
            Event::Page(doc) => {
                if doc.passages.is_empty() {
                    without_text += 1;
                    let _ = writeln!(err, "sourcier: a page holds no text.");
                }
                hand_over(&mut writer, &doc)?;
            }
            Event::Duplicate { .. } => {}
            Event::Failure(e) => {
                let failure = Failure::from(e);
                let _ = writeln!(err, "sourcier: a page was not read: {}.", failure.1);
                first.get_or_insert(failure);
            }
        }
    }
    let report = x.finish();
    if report.documents == 0 {
        return Err(nothing(first, &report, from));
    }
    writer.commit().map_err(store)?;
    summary(err, &report, without_text);
    Ok(())
}
