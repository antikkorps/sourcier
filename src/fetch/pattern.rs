// Decode only unreserved escapes. Reserved escapes must remain distinct
// from delimiters, and escaped wildcard characters must stay literal.
pub(super) fn normalize(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let mut bytes = s.as_bytes();
    while let Some((&b, rest)) = bytes.split_first() {
        bytes = rest;
        if b == b'%'
            && let Some(hex) = rest.get(..2).and_then(|p| std::str::from_utf8(p).ok())
            && hex.bytes().all(|x| x.is_ascii_hexdigit())
            && let Ok(n) = u8::from_str_radix(hex, 16)
        {
            bytes = &rest[2..];
            if n.is_ascii_alphanumeric() || b"-._~".contains(&n) {
                out.push(n as char)
            } else {
                let _ = write!(out, "%{n:02X}");
            }
        } else if !b.is_ascii_graphic() || b == b'%' {
            let _ = write!(out, "%{b:02X}");
        } else {
            out.push(b as char)
        }
    }
    out
}

// Anchor both ends first. The earliest occurrence of each interior
// literal leaves maximal room for the rest, so no search is retried.
pub(super) fn matches(pattern: &str, path: &str) -> bool {
    let (p, end) = pattern
        .strip_suffix('$')
        .map_or((pattern, false), |s| (s, true));
    let Some((first, mut rest)) = p.split_once('*') else {
        return if end { path == p } else { path.starts_with(p) };
    };
    let Some(mut text) = path.strip_prefix(first) else {
        return false;
    };
    if end {
        let (middle, last) = rest.rsplit_once('*').unwrap_or(("", rest));
        let Some(shorter) = text.strip_suffix(last) else {
            return false;
        };
        text = shorter;
        rest = middle;
    }
    for piece in rest.split('*').filter(|s| !s.is_empty()) {
        let Some((_, after)) = text.split_once(piece) else {
            return false;
        };
        text = after;
    }
    true
}
