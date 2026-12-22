#![doc = include_str!("../README.md")]
mod input;
mod passages;
mod text;
mod tokens;
mod tree;

use sha2::{Digest, Sha256};

/// Inclusive input and passage limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum raw HTML length.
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
    /// The page declares a different character set.
    UnsupportedEncoding,
    /// Input bytes are not well-formed UTF-8.
    InvalidUtf8,
}

/// Extract a document from raw HTML without fetching its URL.
pub fn extract(
    html: &[u8],
    url: &str,
    retrieved_at: i64,
    limits: Limits,
) -> Result<Document, ExtractError> {
    input::validate(html, url, limits)?;
    let nodes = tokens::parse(html, limits)?;
    let mut page_sha256 = String::with_capacity(64);
    for byte in Sha256::digest(html) {
        use std::fmt::Write;
        let _ = write!(page_sha256, "{byte:02x}");
    }
    let extracted_text = text::body(&nodes);
    let passages = passages::split(&extracted_text, limits.passage);
    Ok(Document {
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
            Self::UnsupportedEncoding => "page declares an encoding other than UTF-8",
            Self::InvalidUtf8 => "invalid UTF-8 byte sequence",
        })
    }
}

mod fetch;
pub use fetch::*;

#[cfg(feature = "net")]
mod net;
#[cfg(feature = "net")]
pub use net::{NetError, NetTransport};
