use sourcier::{Document, EncodingSource, PageKind};
use std::fmt::{self, Display, Formatter, Write as _};
use std::io::{self, Write};

pub struct Json<'a>(pub &'a str);
impl Display for Json<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for ch in self.0.chars() {
            match ch {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                '\x08' => f.write_str("\\b")?,
                '\x0c' => f.write_str("\\f")?,
                '\0'..='\x1f' | '\u{2028}' | '\u{2029}' => write!(f, "\\u{:04x}", ch as u32)?,
                _ => f.write_char(ch)?,
            }
        }
        f.write_char('"')
    }
}

fn source(s: EncodingSource) -> &'static str {
    match s {
        EncodingSource::Mark => "mark",
        EncodingSource::Header => "header",
        EncodingSource::Meta => "meta",
        EncodingSource::Xml => "xml",
        EncodingSource::Default => "default",
    }
}
const PREFIX: &str = r#"{"schema":"sourcier-v2","type":"#;
fn header(out: &mut impl Write, d: &Document, chain: &[String]) -> io::Result<()> {
    write!(
        out,
        r#"{PREFIX}"document","url":{},"chain":["#,
        Json(&d.url)
    )?;
    for (i, url) in chain.iter().enumerate() {
        if i > 0 {
            out.write_all(b",")?
        }
        write!(out, "{}", Json(url))?;
    }
    metadata(out, d)
}

fn metadata(out: &mut impl Write, d: &Document) -> io::Result<()> {
    let kind = match d.kind {
        PageKind::Html => "html",
        PageKind::Text => "text",
    };
    let end = d.passages.last().map_or(0, |p| p.end);
    write!(
        out,
        r#"],"title":{},"retrieved_at":{},"page_sha256":{},"#,
        Json(&d.title),
        d.retrieved_at,
        Json(&d.page_sha256)
    )?;
    write!(
        out,
        r#""encoding":{},"encoding_source":"{}","kind":"{kind}","#,
        Json(d.encoding.name),
        source(d.encoding.source)
    )?;
    writeln!(
        out,
        r#""text_bytes":{},"after":{},"links_too_long":{}}}"#,
        d.extracted_text.len(),
        Json(&d.extracted_text[end..]),
        d.links_too_long
    )
}

fn notices(err: &mut impl Write, d: &Document) -> io::Result<()> {
    if d.no_index {
        writeln!(
            err,
            "sourcier: Content-Signal: search=no. Do not index this page."
        )?;
    }
    if d.extracted_text.is_empty() {
        writeln!(
            err,
            "sourcier: the page holds no text. Its content may be put in by a script, which this tool does not run."
        )?;
    }
    Ok(())
}

pub fn emit(
    out: &mut impl Write,
    err: &mut impl Write,
    d: &Document,
    chain: &[String],
) -> io::Result<()> {
    notices(err, d)?;
    header(out, d, chain)?;
    let mut end = 0;
    for p in &d.passages {
        let before = Json(&d.extracted_text[end..p.start]);
        write!(
            out,
            r#"{PREFIX}"passage","start":{},"end":{},"#,
            p.start, p.end
        )?;
        writeln!(
            out,
            r#""before":{before},"text":{},"preformatted":{}}}"#,
            Json(&p.text),
            p.preformatted
        )?;
        end = p.end;
    }
    links(out, d)?;
    out.flush()
}

fn links(out: &mut impl Write, d: &Document) -> io::Result<()> {
    for a in &d.links {
        write!(
            out,
            r#"{PREFIX}"link","url":{},"start":{},"end":{},"#,
            Json(&a.url),
            a.start,
            a.end
        )?;
        writeln!(
            out,
            r#""text":{},"nofollow":{}}}"#,
            Json(&a.text),
            a.nofollow
        )?;
    }
    Ok(())
}
