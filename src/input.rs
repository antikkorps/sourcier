use crate::ExtractError;
use html5ever::Attribute;

pub fn decode(bytes: &[u8]) -> Result<&str, ExtractError> {
    if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        return Err(ExtractError::UnsupportedEncoding);
    }
    let text = str::from_utf8(bytes).map_err(|_| ExtractError::InvalidUtf8)?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn unsupported(label: &str) -> bool {
    let label = label.trim().trim_matches(['\'', '"']).trim();
    !label.eq_ignore_ascii_case("utf-8") && !label.eq_ignore_ascii_case("utf8")
}

pub fn rejects_meta(attrs: &[Attribute]) -> bool {
    let attr = |key: &str| {
        attrs
            .iter()
            .find(|a| a.name.local.as_ref() == key)
            .map(|a| a.value.as_ref())
    };
    if attr("charset").is_some_and(unsupported) {
        return true;
    }
    if !attr("http-equiv").is_some_and(|s| s.trim().eq_ignore_ascii_case("content-type")) {
        return false;
    }
    attr("content")
        .unwrap_or_default()
        .split(';')
        .filter_map(|s| s.split_once('='))
        .any(|(key, value)| key.trim().eq_ignore_ascii_case("charset") && unsupported(value))
}
