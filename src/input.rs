use crate::ExtractError;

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
