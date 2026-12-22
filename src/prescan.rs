use crate::EncodingSource;

// WHATWG HTML encoding prescan, restricted to complete tags in the prefix.
// Keep byte slices: the input need not be UTF-8 or even valid in its encoding.
type Bytes<'a> = &'a [u8];

fn delimiter(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'/' | b'>')
}

fn take<'a>(s: &mut Bytes<'a>, stop: impl Fn(u8) -> bool) -> Bytes<'a> {
    let n = s.iter().copied().position(stop).unwrap_or(s.len());
    let (value, rest) = s.split_at(n);
    *s = rest;
    value
}

fn value<'a>(s: &mut Bytes<'a>, end: u8) -> Option<Bytes<'a>> {
    *s = s.trim_ascii_start();
    if let Some(&q @ (b'\'' | b'"')) = s.first() {
        *s = &s[1..];
        let v = take(s, |b| b == q);
        *s = s.get(1..)?;
        Some(v)
    } else {
        Some(take(s, |b| b.is_ascii_whitespace() || b == end))
    }
}

fn content(mut s: Bytes) -> Option<Bytes> {
    while let Some(i) = s
        .windows(7)
        .position(|w| w.eq_ignore_ascii_case(b"charset"))
    {
        s = s[i + 7..].trim_ascii_start();
        if let Some(mut tail) = s.strip_prefix(b"=") {
            return value(&mut tail, b';');
        }
    }
    None
}

#[derive(Default)]
struct Attributes<'a> {
    charset: Option<Bytes<'a>>,
    pragma: Option<Bytes<'a>>,
    content: Option<Bytes<'a>>,
}

impl<'a> Attributes<'a> {
    fn insert(&mut self, key: Bytes, v: Bytes<'a>) {
        if key.eq_ignore_ascii_case(b"charset") {
            self.charset.get_or_insert(v);
        } else if key.eq_ignore_ascii_case(b"http-equiv") {
            self.pragma.get_or_insert(v);
        } else if key.eq_ignore_ascii_case(b"content") {
            self.content.get_or_insert(v);
        }
    }
    fn label(self) -> Option<Bytes<'a>> {
        let v = self.charset.or_else(|| {
            if self.pragma?.eq_ignore_ascii_case(b"content-type") {
                content(self.content?)
            } else {
                None
            }
        })?;
        (!v.trim_ascii().is_empty()).then_some(v)
    }
}

fn attributes<'a>(s: &mut Bytes<'a>) -> Option<Attributes<'a>> {
    let mut attrs = Attributes::default();
    loop {
        take(s, |b| !b.is_ascii_whitespace() && b != b'/');
        if *s.first()? == b'>' {
            *s = &s[1..];
            return Some(attrs);
        }
        // An initial '=' belongs to the name (HTML 'get an attribute').
        let start = *s;
        *s = &s[1..];
        take(s, |b| delimiter(b) || b == b'=');
        let key = &start[..start.len() - s.len()];
        *s = s.trim_ascii_start();
        let v = if let Some(rest) = s.strip_prefix(b"=") {
            *s = rest;
            value(s, b'>')?
        } else {
            b"".as_slice()
        };
        attrs.insert(key, v);
    }
}

// WHATWG "Loop": ordinary start and end tags consume only their attributes.
// The next byte is scanned even inside script, title, or template.
fn meta(mut s: Bytes) -> Option<Bytes> {
    while let Some(i) = s.iter().position(|&b| b == b'<') {
        s = &s[i + 1..];
        if s.starts_with(b"!--") {
            // The opening hyphens can also close the comment.
            s = &s[s.windows(3).position(|w| w == b"-->")? + 3..];
        } else if s.get(..4)?.eq_ignore_ascii_case(b"meta") && delimiter(*s.get(4)?) {
            s = &s[4..];
            if let Some(v) = attributes(&mut s)?.label() {
                return Some(v);
            }
        } else if s
            .strip_prefix(b"/")
            .unwrap_or(s)
            .first()?
            .is_ascii_alphabetic()
        {
            take(&mut s, |b| b.is_ascii_whitespace() || b == b'>');
            attributes(&mut s)?;
        } else if matches!(s.first()?, b'!' | b'?' | b'/') {
            take(&mut s, |b| b == b'>');
        }
    }
    None
}

// WHATWG "get an XML encoding": both names are case-sensitive.
fn xml(s: Bytes) -> Option<Bytes> {
    let s = s.strip_prefix(b"<?xml")?;
    let end = s.iter().position(|&b| b == b'>')?;
    let i = s[..end].windows(8).position(|w| w == b"encoding")?;
    let mut rest = &s[i + 8..];
    take(&mut rest, |b| b > 0x20);
    rest = rest.strip_prefix(b"=")?;
    take(&mut rest, |b| b > 0x20);
    let (&quote @ (b'\'' | b'"'), tail) = rest.split_first()? else {
        return None;
    };
    let label = &tail[..tail.iter().position(|&b| b == quote)?];
    (!label.is_empty() && label.iter().all(|&b| b > 0x20)).then_some(label)
}

pub fn label(prefix: Bytes) -> Option<(Bytes, EncodingSource)> {
    meta(prefix)
        .map(|label| (label, EncodingSource::Meta))
        .or_else(|| xml(prefix).map(|label| (label, EncodingSource::Xml)))
}
