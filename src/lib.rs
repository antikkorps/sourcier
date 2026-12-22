//! Extract passages from caller-supplied HTML.
mod input;
use sha2::{Digest, Sha256};
mod passages;
mod text;
mod tree;
use html5ever::{parse_document, tendril::TendrilSink};

/// Inclusive byte limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum raw HTML length.
    pub page: usize,
    /// Maximum URL length.
    pub url: usize,
    /// Maximum passage length, at least four.
    pub passage: usize,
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
    let mut page_sha256 = String::with_capacity(64);
    for byte in Sha256::digest(html) {
        use std::fmt::Write;
        let _ = write!(page_sha256, "{byte:02x}");
    }
    let nodes = parse_document(tree::Tree::new(), Default::default()).one(input::decode(html)?);
    if nodes.iter().any(|n| n.unsupported) {
        return Err(ExtractError::UnsupportedEncoding);
    }
    let extracted_text = text::body(&nodes);
    let passages = passages::split(&extracted_text, limits.passage.max(4));
    Ok(Document {
        url: url.into(),
        retrieved_at,
        title: text::title(&nodes),
        extracted_text,
        page_sha256,
        passages,
    })
}
