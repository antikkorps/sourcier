use super::{
    ExtractError,
    Refusal::{self, *},
    Response,
};

fn field<'a, E>(r: &'a Response, key: &str) -> Result<Option<&'a str>, Refusal<E>> {
    let mut fields = r
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(key));
    let Some((_, bytes)) = fields.next() else {
        return Ok(None);
    };
    if bytes.iter().any(|&b| b.is_ascii_control() && b != 9) {
        return Err(InvalidHeader);
    }
    let value = std::str::from_utf8(bytes)
        .map_err(|_| InvalidHeader)?
        .trim_matches([' ', '\t']);
    if fields.next().is_some() || (key != "Location" && value.contains(',')) {
        return Err(InvalidHeader);
    }
    Ok(Some(value))
}
fn bounds<E>(r: &Response, mut left: usize) -> Result<(), Refusal<E>> {
    for (name, value) in &r.headers {
        for size in [name.len(), value.len(), 4] {
            left = left.checked_sub(size).ok_or(HeadersTooLarge)?;
        }
    }
    Ok(())
}
pub(super) fn validate<E>(r: &Response, left: usize) -> Result<Option<&str>, Refusal<E>> {
    bounds(r, left)?;
    if field(r, "Content-Encoding")?.is_some_and(|v| !v.eq_ignore_ascii_case("identity")) {
        return Err(Encoding);
    }
    let transfer = field(r, "Transfer-Encoding")?;
    if let Some(len) = field(r, "Content-Length")?
        && (len.is_empty() || !len.bytes().all(|b| b.is_ascii_digit()) || transfer.is_some())
    {
        return Err(InvalidHeader);
    }
    field(r, "Content-Type")?;
    field(r, "Location")
}
pub(super) fn page<E>(
    r: &Response,
    cap: usize,
) -> Result<(crate::PageKind, Option<&str>), Refusal<E>> {
    if r.status != 200 {
        return Err(Status(r.status));
    }
    if r.cut || r.body.len() > cap {
        return Err(Extract(ExtractError::PageTooLarge));
    }
    let mut parts = field(r, "Content-Type")?.ok_or(MediaType)?.split(';');
    let kind = parts.next().unwrap_or_default().trim();
    let kind = if kind.eq_ignore_ascii_case("text/html")
        || kind.eq_ignore_ascii_case("application/xhtml+xml")
    {
        crate::PageKind::Html
    } else if kind.eq_ignore_ascii_case("text/plain") {
        crate::PageKind::Text
    } else {
        return Err(MediaType);
    };
    Ok((kind, charset(parts)?))
}
fn charset<'a, E>(parts: impl Iterator<Item = &'a str>) -> Result<Option<&'a str>, Refusal<E>> {
    let mut label = None;
    for part in parts.filter(|p| !p.trim().is_empty()) {
        let (key, value) = part.split_once('=').ok_or(InvalidHeader)?;
        if key.trim().eq_ignore_ascii_case("charset") {
            if label.is_some() {
                return Err(InvalidHeader);
            }
            let v = value.trim_matches([' ', '\t']);
            let v = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(v);
            if v.is_empty()
                || !v
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
            {
                return Err(InvalidHeader);
            }
            label = Some(v);
        }
    }
    Ok(label)
}

pub(super) fn sitemap<E>(r: &Response, cap: usize) -> Result<(), Refusal<E>> {
    if r.status != 200 {
        return Err(Status(r.status));
    }
    if r.cut || r.body.len() > cap {
        return Err(Extract(ExtractError::PageTooLarge));
    }
    let mut parts = field(r, "Content-Type")?.ok_or(MediaType)?.split(';');
    let media = parts.next().unwrap_or_default().trim();
    if !["text/xml", "application/xml"]
        .iter()
        .any(|m| media.eq_ignore_ascii_case(m))
    {
        return Err(MediaType);
    }
    if charset(parts)?.is_some_and(|c| !c.eq_ignore_ascii_case("utf-8")) {
        return Err(Encoding);
    }
    Ok(())
}
