//! What `find` prints: one line for the search, one per passage found.
use super::Find;
use crate::output::Json;
use indexall::{Found, Match, Scan};
use std::io::{self, Write};

const PREFIX: &str = r#"{"schema":"sourcier-find-v1","type":"#;

fn hit(out: &mut impl Write, rank: usize, found: &Found) -> io::Result<()> {
    let (page, passage) = (found.page, found.passage);
    write!(
        out,
        r#"{PREFIX}"hit","rank":{rank},"score":{},"url":{},"title":{},"#,
        found.score,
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

pub fn emit(out: &mut impl Write, f: &Find, scan: &Scan, found: &[Found]) -> io::Result<()> {
    let pages = scan.pages();
    let passages: usize = pages.iter().map(|p| p.passages.len()).sum();
    let mode = match f.mode {
        Match::Any => "any",
        Match::All => "all",
    };
    writeln!(
        out,
        r#"{PREFIX}"search","query":{},"match":"{mode}","pages":{},"passages":{passages},"hits":{}}}"#,
        Json(&f.query),
        pages.len(),
        found.len()
    )?;
    for (i, h) in found.iter().enumerate() {
        hit(out, i + 1, h)?;
    }
    out.flush()
}
