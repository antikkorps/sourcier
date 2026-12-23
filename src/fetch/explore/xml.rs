//! Strict sitemap subset. A file is validated completely before any URL is scheduled.
#[derive(Default)]
pub(super) struct List {
    pub index: bool,
    pub locations: Vec<String>,
    pub omitted: usize,
}

fn valid(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}')
}
fn reference(s: &str) -> Option<char> {
    Some(match s {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let n = s.strip_prefix('#')?;
            let (digits, base) = n.strip_prefix('x').map_or((n, 10), |v| (v, 16));
            if digits.starts_with('+') {
                return None;
            }
            char::from_u32(u32::from_str_radix(digits, base).ok()?).filter(|&c| valid(c))?
        }
    })
}
fn text(mut s: &str, out: &mut String) -> Option<()> {
    if s.contains("]]>") {
        return None;
    }
    while let Some((head, tail)) = s.split_once('&') {
        out.push_str(head);
        let (entity, rest) = tail.split_once(';')?;
        out.push(reference(entity)?);
        s = rest;
    }
    out.push_str(s);
    Some(())
}

fn attribute<'a>(s: &mut &'a str, name: &str) -> Option<&'a str> {
    let rest = s
        .trim_start()
        .strip_prefix(name)?
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (value, end) = rest[1..].split_once(quote)?;
    if !end.is_empty() && !end.starts_with(char::is_whitespace) {
        return None;
    }
    *s = end;
    Some(value)
}
fn declaration(mut s: &str) -> Option<()> {
    if attribute(&mut s, "version")? != "1.0" {
        return None;
    }
    if s.trim_start().starts_with("encoding")
        && !attribute(&mut s, "encoding")?.eq_ignore_ascii_case("utf-8")
    {
        return None;
    }
    if s.trim_start().starts_with("standalone")
        && !matches!(attribute(&mut s, "standalone")?, "yes" | "no")
    {
        return None;
    }
    s.trim().is_empty().then_some(())
}
#[derive(Default)]
struct Reader<'a> {
    stack: Vec<&'a str>,
    root: bool,
    list: List,
    value: String,
    has_loc: bool,
}
impl<'a> Reader<'a> {
    fn open(&mut self, s: &'a str) -> Option<()> {
        let (name, mut attrs) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        match self.stack.len() {
            0 if !self.root && matches!(name, "urlset" | "sitemapindex") => {
                self.root = true;
                self.list.index = name == "sitemapindex";
                if !attrs.trim().is_empty()
                    && attribute(&mut attrs, "xmlns")?
                        != "http://www.sitemaps.org/schemas/sitemap/0.9"
                {
                    return None;
                }
            }
            1 if name == if self.list.index { "sitemap" } else { "url" } => self.has_loc = false,
            2 if name == "loc" && !self.has_loc => self.has_loc = true,
            2 if matches!(name, "lastmod" | "changefreq" | "priority") => (),
            _ => return None,
        }
        if !attrs.trim().is_empty() {
            return None;
        }
        self.stack.push(name);
        Some(())
    }
    fn close(&mut self, name: &str, cap: usize) -> Option<()> {
        if self.stack.pop()? != name {
            return None;
        }
        if self.stack.len() == 1 && !self.has_loc {
            return None;
        }
        if name == "loc" {
            if self.list.locations.len() < cap {
                self.list.locations.push(self.value.trim().into())
            } else {
                self.list.omitted += 1
            }
        }
        self.value.clear();
        Some(())
    }
    fn chunk(&mut self, raw: &str, literal: bool) -> Option<()> {
        if self.stack.len() != 3 {
            return (!literal && raw.trim().is_empty()).then_some(());
        }
        if literal {
            self.value.push_str(raw)
        } else {
            text(raw, &mut self.value)?
        }
        Some(())
    }
}
pub(super) fn parse(bytes: &[u8], cap: usize) -> Option<List> {
    let mut s = std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).ok()?;
    if !s.chars().all(valid) {
        return None;
    }
    if let Some(rest) = s.strip_prefix("<?xml") {
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let (decl, tail) = rest.split_once("?>")?;
        declaration(decl)?;
        s = tail;
    }
    let mut reader = Reader::default();
    while !s.is_empty() {
        s = token(s, &mut reader, cap)?
    }
    (reader.root && reader.stack.is_empty()).then_some(reader.list)
}
fn token<'a>(s: &'a str, r: &mut Reader<'a>, cap: usize) -> Option<&'a str> {
    if let Some(rest) = s.strip_prefix("<!--") {
        let (comment, tail) = rest.split_once("-->")?;
        return (!comment.contains("--") && !comment.ends_with('-')).then_some(tail);
    }
    if let Some(rest) = s.strip_prefix("<![CDATA[") {
        let (raw, tail) = rest.split_once("]]>")?;
        r.chunk(raw, true)?;
        return Some(tail);
    }
    if let Some(rest) = s.strip_prefix('<') {
        let (tag, tail) = rest.split_once('>')?;
        if let Some(name) = tag.strip_prefix('/') {
            r.close(name.trim_end(), cap)?
        } else if let Some(short) = tag.strip_suffix('/') {
            r.open(short)?;
            r.close(r.stack.last()?, cap)?
        } else {
            r.open(tag)?
        }
        return Some(tail);
    }
    let (raw, tail) = s.split_at(s.find('<').unwrap_or(s.len()));
    r.chunk(raw, false)?;
    Some(tail)
}
