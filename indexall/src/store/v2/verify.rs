//! Reading everything: the pages as they were given, and whether the file
//! is, byte for byte, what a writer makes of them.

use super::build::encode;
use super::head::{CHECK_AT, HEAD};
use super::num::check;
use super::open::Indexed;
use crate::store::Page;
use crate::store::check::valid;
use crate::{Accents, Error, Limits};

impl Indexed {
    fn page(&self, number: u32, read: &mut u32) -> Result<Page, Error> {
        let source = self.source(number)?;
        let left = self.head.passages - u64::from(*read);
        if source.first != *read || source.count == 0 || u64::from(source.count) > left {
            return Err(Error::Corrupt(
                "a page's passages are not where its row says",
            ));
        }
        let mut passages = Vec::with_capacity(source.count as usize);
        for _ in 0..source.count {
            let (page, passage) = self.passage(*read)?;
            if page != number {
                return Err(Error::Corrupt("a passage is filed under another page"));
            }
            passages.push(passage);
            *read += 1;
        }
        Ok(Page {
            url: source.url,
            title: source.title,
            retrieved_at: source.retrieved_at,
            page_sha256: source.page_sha256,
            passages,
        })
    }

    /// Reads everything and checks it: see `verify`.
    pub(crate) fn verify(&self) -> Result<(), Error> {
        verify(self.all()?, &self.limits).map(|_| ())
    }

    /// Every page, in the order they were last read. What a writer would
    /// refuse from a caller is refused from the file too.
    pub(crate) fn pages(&self) -> Result<Vec<Page>, Error> {
        let (mut pages, mut read) = (Vec::new(), 0_u32);
        // Only looked up, never walked: its order cannot reach a result.
        let mut urls = std::collections::HashSet::new();
        for number in 0..self.head.pages as u32 {
            let page = self.page(number, &mut read)?;
            match valid(&page, &self.limits) {
                Err(Error::InvalidPage(why)) => return Err(Error::Corrupt(why)),
                other => other?,
            }
            if !urls.insert(page.url.clone()) {
                return Err(Error::Corrupt("a page kept twice"));
            }
            pages.push(page);
        }
        match u64::from(read) == self.head.passages {
            true => Ok(pages),
            false => Err(Error::Corrupt("passages that belong to no page")),
        }
    }
}

/// The pages of a file read whole and its accent rule, after checking that
/// not a byte differs from what was written. What a writer builds on: it
/// keeps the pages and writes the lists again.
pub(crate) fn pages(all: Vec<u8>, limits: &Limits) -> Result<(Vec<Page>, Accents), Error> {
    // A file too short for a header is refused as one by the opening below.
    let value = all.get(..HEAD).map(|head| {
        let mut blank = head.to_vec();
        blank[CHECK_AT..CHECK_AT + 8].fill(0);
        check(&[&blank, &all[HEAD..]])
    });
    let index = Indexed::memory(all, *limits)?;
    if value != Some(index.head.check) {
        return Err(Error::Corrupt("the file is not what was written"));
    }
    Ok((index.pages()?, index.head.accents))
}

/// The same, and that what was written is what a writer makes of these
/// pages: lists that do not say what the texts do are refused whatever the
/// check value says.
pub(crate) fn verify(all: Vec<u8>, limits: &Limits) -> Result<(Vec<Page>, Accents), Error> {
    let (pages, accents) = pages(all.clone(), limits)?;
    let again = encode(&pages.iter().collect::<Vec<_>>(), accents)?;
    match again == all {
        true => Ok((pages, accents)),
        false => Err(Error::Corrupt("the index does not say what the texts do")),
    }
}
