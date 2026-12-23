//! The reading that comes before the question: pages from a starting URL,
//! in the order exploration fixed, handed to the store, committed together.
use super::{Find, store};
use crate::Failure;
use indexall::{Page, Passage, Settings, Writer};
use sourcier::{
    Document, End, Event, ExploreOptions, ExploreTransport, Explorer, NetError, Report,
};
use std::io::Write;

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
fn hand_over(writer: &mut Writer, doc: &Document) -> Result<(), Failure> {
    if doc.no_index {
        writer.remove(&doc.url);
        return Ok(());
    }
    writer.replace(page(doc)).map_err(store)
}

fn summary(err: &mut impl Write, r: &Report) {
    let end = match r.end {
        End::Exhausted => "no link left to follow",
        End::Pages => "the page limit was reached",
        End::Time => "the time budget ran out",
        End::Caller => "stopped",
    };
    let _ = writeln!(
        err,
        "sourcier: read {} pages in {} attempts ({} failed, {} repeated); {end}.",
        r.documents, r.attempts, r.failures, r.duplicates
    );
}

/// Why a reading that gave no page failed: its first page's reason if one
/// was tried, the starting URL itself if none was.
fn nothing(first: Option<Failure>, r: &Report) -> Failure {
    match first {
        Some(failure) => failure,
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
    let mut first = None;
    // Oldest first, whatever the query: which link is worth following for a
    // question is not decided here.
    loop {
        let oldest = x.pending().next().map(|c| c.id);
        let Some(id) = oldest else { break };
        match x.step(id) {
            Some(Event::Page(doc)) => hand_over(&mut writer, &doc)?,
            Some(Event::Duplicate { .. }) => {}
            Some(Event::Failure(e)) => {
                let failure = Failure::from(e);
                let _ = writeln!(err, "sourcier: a page was not read: {}.", failure.1);
                first.get_or_insert(failure);
            }
            None => break,
        }
    }
    let report = x.finish();
    if report.documents == 0 {
        return Err(nothing(first, &report));
    }
    writer.commit().map_err(store)?;
    summary(err, &report);
    Ok(())
}
