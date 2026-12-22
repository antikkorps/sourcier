use super::{InvalidHttp, NetError};

// RFC 9112 section 7.1.1 permits semicolons inside quoted strings.
pub(super) fn size(line: &[u8]) -> Result<u64, NetError> {
    let end = line.iter().take_while(|b| b.is_ascii_hexdigit()).count();
    let digits = std::str::from_utf8(&line[..end]).map_err(|_| InvalidHttp)?;
    let n = u64::from_str_radix(digits, 16).map_err(|_| InvalidHttp)?;
    let mut rest = &line[end..];
    while !rest.is_empty() {
        rest = space(rest).strip_prefix(b";").ok_or(InvalidHttp)?;
        rest = token(space(rest))?;
        if let Some(value) = space(rest).strip_prefix(b"=") {
            let value = space(value);
            rest = if let Some(s) = value.strip_prefix(b"\"") {
                quoted(s)?
            } else {
                token(value)?
            };
        }
    }
    Ok(n)
}
fn space(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    &s[n..]
}
fn token(s: &[u8]) -> Result<&[u8], NetError> {
    let n = s
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(b))
        .count();
    if n == 0 {
        return Err(InvalidHttp);
    }
    Ok(&s[n..])
}
fn quoted(s: &[u8]) -> Result<&[u8], NetError> {
    let mut escaped = false;
    for (i, &b) in s.iter().enumerate() {
        if b.is_ascii_control() && b != b'\t' {
            return Err(InvalidHttp);
        }
        if !escaped && b == b'"' {
            return Ok(&s[i + 1..]);
        }
        escaped = !escaped && b == b'\\';
    }
    Err(InvalidHttp)
}
