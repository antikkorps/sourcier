//! What `find` prints: one line for the search, one per text found, or per
//! passage when every place is asked.
use super::Find;
use crate::output::Json;
use indexall::{Counted, Each, Match, Scan};
use std::io::{self, Write};

const PREFIX: &str = r#"{"schema":"sourcier-find-v2","type":"#;

fn hit(out: &mut impl Write, rank: usize, counted: &Counted) -> io::Result<()> {
    let found = &counted.found;
    let (page, passage) = (found.page, found.passage);
    write!(
        out,
        r#"{PREFIX}"hit","rank":{rank},"score":{},"also":{},"url":{},"title":{},"#,
        found.score,
        counted.also,
        Json(&page.url),
        Json(&page.title)
    )?;
    write!(
        out,
        r#""retrieved_at":{},"page_sha256":{},"start":{},"end":{},"#,
        page.retrieved_at,
        Json(&page.page_sha256),
        passage.start,
        passage.end
    )?;
    writeln!(
        out,
        r#""preformatted":{},"text":{}}}"#,
        passage.preformatted,
        Json(&passage.text)
    )
}

pub fn emit(out: &mut impl Write, f: &Find, scan: &Scan, found: &[Counted]) -> io::Result<()> {
    let pages = scan.pages();
    let passages: usize = pages.iter().map(|p| p.passages.len()).sum();
    let mode = match f.mode {
        Match::Any => "any",
        Match::All => "all",
    };
    let same = match f.each {
        Each::Text => "one",
        Each::Passage => "all",
    };
    writeln!(
        out,
        r#"{PREFIX}"search","query":{},"match":"{mode}","same_text":"{same}","pages":{},"passages":{passages},"hits":{}}}"#,
        Json(&f.query),
        pages.len(),
        found.len()
    )?;
    for (i, h) in found.iter().enumerate() {
        hit(out, i + 1, h)?;
    }
    out.flush()
}
