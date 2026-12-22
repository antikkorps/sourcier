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
        let key = take(s, |b| delimiter(b) || b == b'=');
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

// Unlike a bare byte prescan, ignore apparent declarations in raw text.
fn skip_raw<'a>(mut s: Bytes<'a>, name: Bytes) -> Option<Bytes<'a>> {
    while let Some(i) = s.windows(2).position(|w| w == b"</") {
        s = &s[i + 2..];
        if s.get(..name.len())?.eq_ignore_ascii_case(name) && delimiter(*s.get(name.len())?) {
            s = &s[name.len()..];
            attributes(&mut s)?;
            return Some(s);
        }
    }
    None
}

fn raw(name: Bytes) -> bool {
    [
        b"script".as_slice(),
        b"style",
        b"title",
        b"textarea",
        b"xmp",
        b"iframe",
        b"noembed",
        b"noframes",
        b"noscript",
    ]
    .iter()
    .any(|tag| name.eq_ignore_ascii_case(tag))
}

pub fn label(mut s: Bytes) -> Option<Bytes> {
    while let Some(i) = s.iter().position(|&b| b == b'<') {
        s = &s[i + 1..];
        if let Some(comment) = s.strip_prefix(b"!--") {
            s = &comment[comment.windows(3).position(|w| w == b"-->")? + 3..];
        } else if matches!(s.first()?, b'!' | b'?' | b'/') {
            take(&mut s, |b| b == b'>');
        } else if s[0].is_ascii_alphabetic() {
            let name = take(&mut s, delimiter);
            let attrs = attributes(&mut s)?;
            if name.eq_ignore_ascii_case(b"meta")
                && let Some(v) = attrs.label()
            {
                return Some(v);
            }
            if name.eq_ignore_ascii_case(b"plaintext") {
                return None;
            }
            if raw(name) {
                s = skip_raw(s, name)?;
            }
        }
    }
    None
}
