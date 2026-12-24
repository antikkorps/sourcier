use crate::ExtractError;

pub fn validate_limits(limits: crate::Limits) -> Result<(), ExtractError> {
    if limits.attributes == 0
        || limits.links == 0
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

pub fn valid_text(part: &[u8]) -> Result<&str, ExtractError> {
    if let Some(n) = part.iter().position(|&b| b == 0) {
        str::from_utf8(&part[..n]).map_err(|_| ExtractError::InvalidUtf8)?;
        return Err(ExtractError::InvalidPage);
    }
    str::from_utf8(part).map_err(|_| ExtractError::InvalidUtf8)
}
