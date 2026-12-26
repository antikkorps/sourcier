//! The rows only a shown hit or a reading of every page needs: a page's
//! own, a passage's, and their texts.

use super::head::{PAGE_ROW, PLACE_ROW, Part};
use super::num::{le32, le64};
use super::open::Indexed;
use crate::Error;
use crate::store::Passage;
use std::borrow::Cow;

/// A page without its passages.
pub(crate) struct Row {
    pub url: String,
    pub title: String,
    pub retrieved_at: i64,
    pub page_sha256: String,
    pub first: u32,
    pub count: u32,
}

fn text(bytes: Cow<'_, [u8]>, otherwise: &'static str) -> Result<String, Error> {
    String::from_utf8(bytes.into_owned()).map_err(|_| Error::Corrupt(otherwise))
}

impl Indexed {
    /// A page's own row and texts.
    pub(crate) fn source(&self, page: u32) -> Result<Row, Error> {
        if u64::from(page) >= self.head.pages {
            return Err(Error::Corrupt(
                "a passage names a page the store does not hold",
            ));
        }
        let row = self.read(Part::Pages, u64::from(page) * PAGE_ROW as u64, PAGE_ROW)?;
        let (url, title) = (le32(&row, 8) as usize, le32(&row, 12) as usize);
        let limits = &self.limits;
        if url > limits.url_bytes {
            return Err(Error::UrlTooLong {
                limit: limits.url_bytes,
                bytes: url,
            });
        }
        if title > limits.title_bytes {
            return Err(Error::TitleTooLong {
                limit: limits.title_bytes,
                bytes: title,
            });
        }
        let both = url.checked_add(title).ok_or(Error::Overflow)?;
        let texts = self.read(Part::Texts, le64(&row, 0), both)?;
        Ok(Row {
            url: text(Cow::Borrowed(&texts[..url]), "a text is not UTF-8")?,
            title: text(Cow::Borrowed(&texts[url..]), "a text is not UTF-8")?,
            retrieved_at: le64(&row, 16) as i64,
            page_sha256: text(Cow::Borrowed(&row[24..88]), "a digest is not text")?,
            first: le32(&row, 88),
            count: le32(&row, 92),
        })
    }

    /// A passage and the number of its page.
    pub(crate) fn passage(&self, passage: u32) -> Result<(u32, Passage), Error> {
        let at = self.known(passage)? as u64 * PLACE_ROW as u64;
        let row = self.read(Part::Places, at, PLACE_ROW)?;
        let (page, len) = (le32(&row, 0), le32(&row, 12) as usize);
        if len > self.limits.passage_bytes {
            // Named by its place in its page, as the writer names it.
            let first = self.source(page)?.first;
            return Err(Error::PassageTooLong {
                limit: self.limits.passage_bytes,
                bytes: len,
                passage: passage.saturating_sub(first) as usize,
            });
        }
        let preformatted = match row[32] {
            0 => false,
            1 => true,
            _ => return Err(Error::Corrupt("a flag that is neither yes nor no")),
        };
        let found = Passage {
            text: text(
                self.read(Part::Texts, le64(&row, 4), len)?,
                "a text is not UTF-8",
            )?,
            start: le64(&row, 16),
            end: le64(&row, 24),
            preformatted,
        };
        Ok((page, found))
    }
}
