//! What a page must be to be kept. The writer asks it of what it is given,
//! and the reader of what it finds in the file: a file is never trusted more
//! than a caller.

use super::Page;
use crate::{Error, Limits};

fn sized(page: &Page, limits: &Limits) -> Result<(), Error> {
    if page.url.len() > limits.url_bytes {
        return Err(Error::UrlTooLong {
            limit: limits.url_bytes,
            bytes: page.url.len(),
        });
    }
    if page.title.len() > limits.title_bytes {
        return Err(Error::TitleTooLong {
            limit: limits.title_bytes,
            bytes: page.title.len(),
        });
    }
    match page
        .passages
        .iter()
        .position(|p| p.text.len() > limits.passage_bytes)
    {
        Some(i) => Err(Error::PassageTooLong {
            limit: limits.passage_bytes,
            bytes: page.passages[i].text.len(),
            passage: i,
        }),
        None => Ok(()),
    }
}

/// Limits first, then what makes no sense whatever the limits.
pub(crate) fn valid(page: &Page, limits: &Limits) -> Result<(), Error> {
    sized(page, limits)?;
    if page.url.is_empty() {
        return Err(Error::InvalidPage("its URL is empty"));
    }
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if page.page_sha256.len() != 64 || !page.page_sha256.bytes().all(hex) {
        return Err(Error::InvalidPage(
            "its digest is not 64 lower-case hexadecimal digits",
        ));
    }
    let mut after = 0;
    for p in &page.passages {
        let spans = p.end.checked_sub(p.start) == Some(p.text.len() as u64);
        if p.text.is_empty() || p.start < after || !spans {
            return Err(Error::InvalidPage(
                "a passage is empty, out of order, or not as long as its offsets say",
            ));
        }
        after = p.end;
    }
    Ok(())
}
