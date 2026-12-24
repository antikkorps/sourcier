#![doc = include_str!("../README.md")]
mod attributes;
mod encoding;
mod prescan;
pub use encoding::{EncodingInfo, EncodingSource};
mod input;
mod links;
mod passages;
mod plain;
mod text;
mod tokens;
mod tree;

use sha2::{Digest, Sha256};

/// Inclusive input and passage limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Separate byte ceiling for the raw page and for all reported link URLs combined.
    /// Decoded UTF-8 can occupy up to three times this size.
    pub page: usize,
    /// Maximum URL length.
    pub url: usize,
    /// Maximum passage length, at least four.
    pub passage: usize,
    /// Maximum element depth, counting the HTML root as one and including implicit elements.
    pub depth: usize,
    /// Maximum attributes on one tag, counted where each starts.
    pub attributes: usize,
    /// Text-bearing anchors with href, before destination filtering.
    pub links: usize,
}

/// Interpretation selected by the caller or final Content-Type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageKind {
    /// HTML or XHTML.
    Html,
    /// Literal plain text.
    Text,
}

/// Shared source metadata and passages in reading order.
#[derive(Debug)]
pub struct Document {
    /// A robots search signal on at least one hop forbids indexing.
    pub no_index: bool,
    /// How the bytes were interpreted.
    pub kind: PageKind,
    /// Selected character encoding and its origin.
    pub encoding: EncodingInfo,
    /// Opaque source identifier.
    pub url: String,
    /// Normalized page title, empty when absent.
    pub title: String,
    /// Blocks joined by newlines.
    pub extracted_text: String,
    /// UTC Unix seconds supplied by the caller.
    pub retrieved_at: i64,
    /// Lowercase hexadecimal digest of the original bytes.
    pub page_sha256: String,
    /// Ordered slices of the extracted text.
    pub passages: Vec<Passage>,
    /// Links in document order, empty for plain text.
    pub links: Vec<Link>,
    /// Otherwise eligible destinations exceeding the URL byte limit.
    pub links_too_long: usize,
}

/// One occurrence of a link in the extracted text.
#[derive(Debug, PartialEq, Eq)]
pub struct Link {
    /// Absolute HTTP(S) destination without a fragment.
    pub url: String,
    /// Inclusive UTF-8 byte offset.
    pub start: usize,
    /// Exclusive UTF-8 byte offset.
    pub end: usize,
    /// Exact slice of the extracted text.
    pub text: String,
    /// The rel attribute contains nofollow, ugc or sponsored.
    pub nofollow: bool,
}

/// A fragment with byte offsets into its document's extracted text.
#[derive(Debug)]
pub struct Passage {
    /// Whether this slice came from plain text or a preformatted HTML block.
    pub preformatted: bool,
    /// Inclusive start.
    pub start: usize,
    /// Exclusive end.
    pub end: usize,
    /// Plain text between these offsets.
    pub text: String,
}

/// Which link limit the page exceeded.
#[derive(Debug, PartialEq, Eq)]
pub enum LinkLimit {
    /// Number of text-bearing anchors before filtering.
    Count,
    /// Total serialized bytes of the reported URLs.
    UrlBytes,
}

/// Reason extraction failed.
#[derive(Debug, PartialEq, Eq)]
pub enum ExtractError {
    /// Zero size or a passage limit below four bytes.
    InvalidLimits,
    /// Missing source identifier.
    EmptyUrl,
    /// Source identifier exceeds the byte limit.
    UrlTooLong,
    /// Page exceeds the byte limit.
    PageTooLarge,
    /// Element nesting exceeds the depth limit.
    TooDeep,
    /// A tag starts more attributes than the limit.
    TooManyAttributes,
    /// The anchor count or combined URL size exceeded its limit.
    TooManyLinks(LinkLimit),
    /// Empty input or embedded NUL.
    InvalidPage,
    /// The winning label is unknown or forbidden.
    UnsupportedEncoding,
    /// Input bytes are not well-formed UTF-8.
    InvalidUtf8,
    /// Malformed data in a non-UTF-8 encoding.
    InvalidByteSequence,
}

/// Extract a document from raw HTML without fetching its URL.
/// Decoding and parsing report the first fault encountered in reading order.
pub fn extract(
    html: &[u8],
    url: &str,
    retrieved_at: i64,
    limits: Limits,
) -> Result<Document, ExtractError> {
    extract_with_charset(html, url, retrieved_at, limits, None)
}

/// Extract using the optional unquoted HTTP charset label. A leading BOM wins.
pub fn extract_with_charset(
    html: &[u8],
    url: &str,
    retrieved_at: i64,
    limits: Limits,
    charset: Option<&str>,
) -> Result<Document, ExtractError> {
    extract_with_kind(html, url, retrieved_at, limits, PageKind::Html, charset)
}

/// Extract an explicit page kind with an optional unquoted HTTP charset.
pub fn extract_with_kind(
    bytes: &[u8],
    url: &str,
    retrieved_at: i64,
    limits: Limits,
    kind: PageKind,
    charset: Option<&str>,
) -> Result<Document, ExtractError> {
    input::validate(bytes, url, limits)?;
    let (codec, source, payload) = encoding::select(bytes, charset, kind)?;
    let (title, body, links, links_too_long) = match kind {
        PageKind::Html => {
            let nodes = tokens::parse(payload, limits, codec)?;
            let body = text::body(&nodes);
            let (links, skipped) = links::read(&nodes, &body.text, url, limits, codec)?;
            (text::title(&nodes), body, links, skipped)
        }
        PageKind::Text => (String::new(), plain::read(payload, codec)?, vec![], 0),
    };
    let passages = passages::split(&body, limits.passage);
    Ok(Document {
        no_index: false,
        kind,
        encoding: EncodingInfo {
            name: codec.name(),
            source,
        },
        url: url.into(),
        retrieved_at,
        title,
        extracted_text: body.text,
        page_sha256: fingerprint(bytes),
        passages,
        links,
        links_too_long,
    })
}

impl std::error::Error for ExtractError {}

impl std::fmt::Display for ExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidLimits => {
                "limits must be positive and passages must allow at least four bytes"
            }
            Self::EmptyUrl => "missing page URL",
            Self::UrlTooLong => "URL exceeds the byte limit",
            Self::PageTooLarge => "page exceeds the byte limit",
            Self::TooDeep => "element nesting exceeds the depth limit",
            Self::TooManyAttributes => "a tag exceeds the attribute limit",
            Self::TooManyLinks(LinkLimit::Count) => "page exceeds the link count limit",
            Self::TooManyLinks(LinkLimit::UrlBytes) => {
                "combined link URLs exceed the page byte limit"
            }
            Self::InvalidPage => "empty page or embedded NUL",
            Self::UnsupportedEncoding => "unknown or forbidden encoding",
            Self::InvalidUtf8 => "invalid UTF-8 byte sequence",
            Self::InvalidByteSequence => "invalid byte sequence in the selected encoding",
        })
    }
}

mod fetch;
pub use fetch::*;

#[cfg(feature = "net")]
mod net;
#[cfg(feature = "net")]
pub use net::{NetError, NetTransport};

fn fingerprint(bytes: &[u8]) -> String {
    let mut hash = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        use std::fmt::Write;
        let _ = write!(hash, "{byte:02x}");
    }
    hash
}
