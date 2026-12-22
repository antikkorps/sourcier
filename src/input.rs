use crate::ExtractError;
use html5ever::Attribute;

fn unsupported(label: &str) -> bool {
    let label = label.trim().trim_matches(['\'', '"']).trim();
    !label.is_empty() && !label.eq_ignore_ascii_case("utf-8") && !label.eq_ignore_ascii_case("utf8")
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

pub fn validate_limits(limits: crate::Limits) -> Result<(), ExtractError> {
    if limits.tag == 0
        || limits.depth == 0
        || limits.page == 0
        || limits.url == 0
        || limits.passage < 4
    {
        return Err(ExtractError::InvalidLimits);
    }
    Ok(())
}

pub fn validate(bytes: &[u8], url: &str, limits: crate::Limits) -> Result<(), ExtractError> {
    validate_limits(limits)?;
    if url.is_empty() {
        return Err(ExtractError::EmptyUrl);
    }
    if url.len() > limits.url {
        return Err(ExtractError::UrlTooLong);
    }
    if bytes.len() > limits.page {
        return Err(ExtractError::PageTooLarge);
    }
    if bytes.is_empty() {
        return Err(ExtractError::InvalidPage);
    }
    Ok(())
}
