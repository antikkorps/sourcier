use crate::{Document, ExtractError, Limits};
use std::net::{IpAddr, SocketAddr};

/// Policy for a single call, including extraction bounds.
#[derive(Clone, Debug)]
pub struct FetchLimits {
    /// Stage 1 bounds.
    pub extract: Limits,
    /// Maximum page redirects. Zero forbids them.
    pub redirects: usize,
    /// Maximum robots bytes, at least 512000.
    pub robots: usize,
    /// Permitted lowercase scheme and effective port pairs.
    pub allowed: Vec<(String, u16)>,
    /// Maximum answers per host.
    pub addresses: usize,
    /// Maximum response field bytes including separators.
    pub headers: usize,
}
impl FetchLimits {
    /// HTTPS on 443, 500 KiB robots, 64 answers and 64 KiB headers.
    pub fn new(extract: Limits, redirects: usize) -> Self {
        Self {
            extract,
            redirects,
            robots: 512000,
            allowed: vec![("https".into(), 443)],
            addresses: 64,
            headers: 65536,
        }
    }
}
/// A single GET. Connect only to the supplied socket address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Pinned peer and port.
    pub address: SocketAddr,
    /// HTTP or HTTPS in lowercase.
    pub scheme: String,
    /// Canonical host for authority and certificate validation.
    pub host: String,
    /// Origin-form target including query.
    pub path: String,
    /// Application headers.
    pub headers: [(&'static str, &'static str); 3],
    /// Body byte cap.
    pub limit: usize,
    /// Header byte cap.
    pub header_limit: usize,
}
/// Unprocessed result of one GET.
#[derive(Clone, Debug)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Individual fields, preserving repeats.
    pub headers: Vec<(String, Vec<u8>)>,
    /// Raw bytes up to the requested cap.
    pub body: Vec<u8>,
    /// True if more bytes existed.
    pub cut: bool,
}
/// Stateless I/O boundary. Enforce caps while reading.
/// Build the Host header from [Request::host], which excludes the port.
/// Append the port from [Request::address] unless it is the scheme default
/// (443 for HTTPS, 80 for HTTP).
pub trait Transport {
    /// Failure returned by the adapter.
    type Error: std::error::Error;
    /// All addresses in preference order, never truncate.
    fn resolve(&mut self, host: &str) -> Result<Vec<IpAddr>, Self::Error>;
    /// No lookup, redirects, cookies, credentials, referrer or decoding.
    fn get(&mut self, request: Request) -> Result<Response, Self::Error>;
}
/// A complete page ready for extraction.
#[derive(Debug, PartialEq, Eq)]
pub struct FetchedPage {
    /// A robots search signal on at least one hop forbids indexing.
    pub no_index: bool,
    /// Kind declared by the final response.
    pub kind: crate::PageKind,
    /// Unquoted charset token from the final HTTP response.
    pub charset: Option<String>,
    /// Unmodified bytes.
    pub bytes: Vec<u8>,
    /// Final canonical URL.
    pub url: String,
    /// Page URLs including both endpoints.
    pub chain: Vec<String>,
    /// Caller-supplied Unix seconds.
    pub retrieved_at: i64,
}
/// Failure at a particular hop.
#[derive(Debug, PartialEq, Eq)]
pub struct FetchError<E> {
    /// Canonical URL or redacted input description.
    pub url: String,
    /// Rule or operation that failed.
    pub reason: Refusal<E>,
}
impl<E: std::error::Error> std::error::Error for FetchError<E> {}
mod display;
/// Distinct causes of a failed fetch.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal<E> {
    /// Additional exploration restriction.
    Exploration(Restriction),
    /// Malformed URL or missing host.
    InvalidUrl,
    /// Scheme disabled.
    Scheme,
    /// User information present.
    Credentials,
    /// Port disabled for scheme.
    Port,
    /// Unsafe address.
    NonPublic,
    /// No address returned.
    Empty,
    /// Address cap exceeded.
    TooMany,
    /// HTTPS redirect to HTTP.
    Downgrade,
    /// Malformed redirect target.
    InvalidLocation,
    /// No redirect target.
    MissingLocation,
    /// Redirect budget exhausted.
    RedirectLimit,
    /// Robots rule denies access.
    Disallowed,
    /// An AI group or content signal refused the page.
    AiRefused {
        /// Canonical robots product token or wildcard.
        group: &'static str,
        /// True for an ai-input refusal, false for a path rule.
        signal: bool,
    },
    /// Robots unavailable or refused.
    Robots(Box<FetchError<E>>),
    /// Unacceptable status.
    Status(u16),
    /// Missing or unsupported page type.
    MediaType,
    /// Unexpected content coding.
    Encoding,
    /// Ambiguous or malformed field.
    InvalidHeader,
    /// Response headers exceed cap.
    HeadersTooLarge,
    /// Stage 1 refusal.
    Extract(ExtractError),
    /// Resolution failed.
    Resolve(E),
    /// Request failed.
    Get(E),
}
mod address;
mod headers;
mod pattern;
mod policy;
mod robots;
pub use policy::fetch;

/// Fetch and extract with the final URL and caller's timestamp.
pub fn fetch_and_extract<T: Transport>(
    url: &str,
    time: i64,
    l: &FetchLimits,
    f: &mut T,
) -> Result<Document, FetchError<T::Error>> {
    let p = fetch(url, time, l, f)?;
    p.extract(l.extract).map_err(|e| FetchError {
        url: p.url,
        reason: Refusal::Extract(e),
    })
}
mod explore;
pub use explore::*;
mod target;

impl FetchedPage {
    /// Extract while retaining robots indexing restrictions from the entire chain.
    pub fn extract(&self, limits: Limits) -> Result<Document, ExtractError> {
        let mut d = crate::extract_with_kind(
            &self.bytes,
            &self.url,
            self.retrieved_at,
            limits,
            self.kind,
            self.charset.as_deref(),
        )?;
        d.no_index = self.no_index;
        Ok(d)
    }
}
