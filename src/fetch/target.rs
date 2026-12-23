use super::{Refusal::*, policy::fail, *};
use url::Url;
pub(super) fn parse<E>(raw: &str, base: Option<&Url>, max: usize) -> Result<Url, FetchError<E>> {
    let context = base.map_or("<input>", Url::as_str);
    if raw.len() > max {
        return Err(fail(context, Extract(ExtractError::UrlTooLong)));
    }
    let mut u = Url::options().base_url(base).parse(raw).map_err(|_| {
        fail(
            context,
            if base.is_some() {
                InvalidLocation
            } else {
                InvalidUrl
            },
        )
    })?;
    if !u.username().is_empty() || u.password().is_some() {
        return Err(fail(context, Credentials));
    }
    if u.as_str().len() > max {
        return Err(fail(context, Extract(ExtractError::UrlTooLong)));
    }
    u.set_fragment(None);
    if base.is_some_and(|b| b.scheme() == "https") && u.scheme() == "http" {
        return Err(fail(u.as_str(), Downgrade));
    }
    Ok(u)
}
pub(super) fn redirect<E>(
    u: &Url,
    location: Option<&str>,
    left: &mut usize,
    max: usize,
) -> Result<Url, FetchError<E>> {
    *left = left
        .checked_sub(1)
        .ok_or_else(|| fail(u.as_str(), RedirectLimit))?;
    let raw = location.ok_or_else(|| fail(u.as_str(), MissingLocation))?;
    if raw.is_empty() {
        return Err(fail(u.as_str(), InvalidLocation));
    }
    parse(raw, Some(u), max)
}
pub(super) fn port<E>(limits: &FetchLimits, u: &Url) -> Result<u16, Refusal<E>> {
    if !matches!(u.scheme(), "https" | "http")
        || !limits.allowed.iter().any(|(s, _)| s == u.scheme())
    {
        return Err(Scheme);
    }
    let port = u.port_or_known_default().ok_or(Port)?;
    if !limits
        .allowed
        .iter()
        .any(|(s, p)| s == u.scheme() && *p == port)
    {
        return Err(Port);
    }
    Ok(port)
}
