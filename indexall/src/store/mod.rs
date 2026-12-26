//! Where passages are kept: one file, written whole beside the old one and
//! renamed over it, so that a write is whole or absent whatever happens to
//! the process (docs/SPEC.md, stage 4c, "Writing is safe by construction").

mod check;
mod file;
mod format;
#[cfg(test)]
mod format1_tests;
mod lock;
#[cfg(test)]
mod malformed_tests;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod robustness_tests;
mod scan;
mod scratch;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod v2;
mod whole;
mod writer;

pub use scan::{Counted, Each, Found, Scan, Source};
pub use writer::Writer;

/// A page as it was read, with its passages in reading order.
///
/// A store checks what it can see: an address that is not empty, a digest
/// of 64 lower-case hexadecimal digits, passages that are not empty, in
/// order, each as long as its offsets say. It never sees the page's bytes
/// nor its extracted text, so it **trusts the caller** that the digest is
/// that of the bytes read and that each passage is the slice of the
/// extracted text its offsets name. Whoever reads a hit relies on both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Where it was read: any non-empty text, compared byte for byte.
    pub url: String,
    pub title: String,
    /// UTC Unix seconds.
    pub retrieved_at: i64,
    /// SHA-256 of the page's bytes, 64 lower-case hexadecimal digits.
    pub page_sha256: String,
    pub passages: Vec<Passage>,
}

/// One passage of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub text: String,
    /// Where it sits in the page's extracted text, in bytes; `end` excluded.
    pub start: u64,
    pub end: u64,
    pub preformatted: bool,
}

pub(crate) const FILE: &str = "passages.bin";
pub(crate) const SCRATCH: &str = "passages.tmp";
pub(crate) const LOCK: &str = "writer.lock";
