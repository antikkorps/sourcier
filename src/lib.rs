//! Extract passages from caller-supplied HTML.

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
pub enum ExtractError {}

/// Extract a document from raw HTML without fetching its URL.
pub fn extract(
    _html: &[u8],
    url: &str,
    retrieved_at: i64,
    _limits: Limits,
) -> Result<Document, ExtractError> {
    Ok(Document {
        url: url.into(),
        retrieved_at,
        title: String::new(),
        extracted_text: String::new(),
        page_sha256: String::new(),
        passages: Vec::new(),
    })
}
