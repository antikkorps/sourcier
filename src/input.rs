use crate::ExtractError;
use crate::tree::{Node, Tree};
use html5ever::{Attribute, parse_document, tendril::TendrilSink};

pub fn parse(bytes: &[u8], limit: usize) -> Result<Vec<Node>, ExtractError> {
    if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        return Err(ExtractError::UnsupportedEncoding);
    }
    let mut parser = parse_document(Tree::new(limit), Default::default());
    // An ASCII delimiter cannot split UTF-8. Only the parser decides whether it
    // closes a tag. Stop before decoding the next piece if the sink saw overflow.
    for piece in bytes.split_inclusive(|&byte| byte == b'>') {
        if piece.contains(&0) {
            return Err(ExtractError::InvalidPage);
        }
        let text = str::from_utf8(piece).map_err(|_| ExtractError::InvalidUtf8)?;
        parser.process(text.into());
        parser.tokenizer.sink.sink.check_depth()?;
    }
    parser.finish()
}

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

pub fn validate(bytes: &[u8], url: &str, limits: crate::Limits) -> Result<(), ExtractError> {
    if limits.depth == 0 || limits.page == 0 || limits.url == 0 || limits.passage < 4 {
        return Err(ExtractError::InvalidLimits);
    }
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
