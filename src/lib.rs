#![doc = include_str!("../README.md")]
mod encoding;
mod prescan;
pub use encoding::{EncodingInfo, EncodingSource};
mod input;
mod passages;
mod text;
mod tokens;
mod tree;

use sha2::{Digest, Sha256};

/// Inclusive input and passage limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum raw HTML length in bytes. Decoded UTF-8 can occupy up to three times this size.
    pub page: usize,
    /// Maximum URL length.
    pub url: usize,
    /// Maximum passage length, at least four.
    pub passage: usize,
    /// Maximum element depth, counting the HTML root as one and including implicit elements.
    pub depth: usize,
    /// Maximum bytes in one tag or comment, including delimiters.
    pub tag: usize,
}

/// Shared source metadata and passages in reading order.
#[derive(Debug)]
pub struct Document {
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
}

/// A fragment with byte offsets into its document's extracted text.
#[derive(Debug)]
pub struct Passage {
    /// Whether this slice came from a preformatted HTML block.
    pub preformatted: bool,
    /// Inclusive start.
    pub start: usize,
    /// Exclusive end.
    pub end: usize,
    /// Plain text between these offsets.
    pub text: String,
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
    /// HTML exceeds the byte limit.
    PageTooLarge,
    /// Element nesting exceeds the depth limit.
    TooDeep,
    /// A tag or comment exceeds its byte limit.
    TagTooLong,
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
    input::validate(html, url, limits)?;
    let (codec, source, payload) = encoding::select(html, charset)?;
    let nodes = tokens::parse(payload, limits, codec)?;
    let mut page_sha256 = String::with_capacity(64);
    for byte in Sha256::digest(html) {
        use std::fmt::Write;
        let _ = write!(page_sha256, "{byte:02x}");
    }
    let body = text::body(&nodes);
    let passages = passages::split(&body, limits.passage);
    let extracted_text = body.text;
    Ok(Document {
        encoding: EncodingInfo {
            name: codec.name(),
            source,
        },
        url: url.into(),
        retrieved_at,
        title: text::title(&nodes),
        extracted_text,
        page_sha256,
        passages,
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
            Self::TagTooLong => "tag or comment exceeds the byte limit",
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
