//! The fixed start of the file: what it is, the counts every score needs,
//! and the size of each section, checked against the counts and the file
//! before anything else is read.

use super::num::{le32, le64};
use crate::{Accents, Error, Limits};

pub(crate) const MAGIC: &[u8; 8] = b"indexall";
pub(crate) const FORMAT: u32 = 2;
pub(crate) const HEAD: usize = 120;
pub(crate) const PAGE_ROW: usize = 96;
pub(crate) const PLACE_ROW: usize = 33;
pub(crate) const WORD_ROW: usize = 28;
const PARTS: usize = 8;
/// Where the check value is, among the header's bytes.
pub(crate) const CHECK_AT: usize = 48;

/// The sections, in the order the file holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Pages,
    Lengths,
    Same,
    Places,
    Words,
    Letters,
    Lists,
    Texts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    pub accents: Accents,
    pub pages: u64,
    pub passages: u64,
    /// Distinct words.
    pub words: u64,
    /// Words in all the passages.
    pub total: u64,
    pub check: u64,
    pub sizes: [u64; PARTS],
}

impl Head {
    pub(crate) fn bytes(&self) -> [u8; HEAD] {
        let mut out = [0_u8; HEAD];
        out[..8].copy_from_slice(MAGIC);
        out[8..12].copy_from_slice(&FORMAT.to_le_bytes());
        let (a, b, c) = char::UNICODE_VERSION;
        out[12..16].copy_from_slice(&[a, b, c, self.accents as u8]);
        let counts = [self.pages, self.passages, self.words, self.total];
        let numbers = counts.iter().chain([&self.check]).chain(&self.sizes);
        for (k, n) in numbers.enumerate() {
            out[16 + 8 * k..24 + 8 * k].copy_from_slice(&n.to_le_bytes());
        }
        out
    }

    /// Where a section starts in the file.
    pub(crate) fn start(&self, part: Part) -> u64 {
        HEAD as u64 + self.sizes[..part as usize].iter().sum::<u64>()
    }

    /// The header of a file of `len` bytes, or why it is not one.
    pub(crate) fn parse(bytes: &[u8], len: u64, limits: &Limits) -> Result<Self, Error> {
        if bytes.len() < HEAD {
            return Err(Error::Corrupt("the file ends before its content does"));
        }
        let accents = kind(bytes)?;
        let n = |k: usize| le64(bytes, 16 + 8 * k);
        let head = Self {
            accents,
            pages: n(0),
            passages: n(1),
            words: n(2),
            total: n(3),
            check: n(4),
            sizes: std::array::from_fn(|k| n(5 + k)),
        };
        head.fits(len, limits)?;
        Ok(head)
    }

    fn fits(&self, len: u64, limits: &Limits) -> Result<(), Error> {
        if self.passages > limits.passages as u64 {
            return Err(Error::TooManyPassages {
                limit: limits.passages,
                passages: self.passages as usize,
            });
        }
        // Every page kept has a passage at least, and a writer numbers
        // passages on four bytes.
        if self.pages > self.passages || self.passages > u64::from(u32::MAX) {
            return Err(Error::Corrupt("more pages than passages"));
        }
        self.sized(len)
    }

    /// Each section has the size its count gives, and the file ends where
    /// the sections do.
    fn sized(&self, len: u64) -> Result<(), Error> {
        let rows = [
            (Part::Pages, self.pages, PAGE_ROW),
            (Part::Lengths, self.passages, 4),
            (Part::Same, self.passages, 8),
            (Part::Places, self.passages, PLACE_ROW),
            (Part::Words, self.words, WORD_ROW),
        ];
        let sized = |(part, count, row): &(Part, u64, usize)| {
            count.checked_mul(*row as u64) == Some(self.sizes[*part as usize])
        };
        if !rows.iter().all(sized) {
            return Err(Error::Corrupt("a section is not the size its count gives"));
        }
        let all = self
            .sizes
            .iter()
            .try_fold(HEAD as u64, |sum, s| sum.checked_add(*s));
        match all == Some(len) {
            true => Ok(()),
            false => Err(Error::Corrupt(
                "the file does not end where its content does",
            )),
        }
    }
}

/// What the first sixteen bytes say: this store, this format, this build's
/// Unicode, and the accent rule.
fn kind(bytes: &[u8]) -> Result<Accents, Error> {
    if &bytes[..8] != MAGIC {
        return Err(Error::Corrupt("not a file of this store"));
    }
    match le32(bytes, 8) {
        FORMAT => {}
        found => return Err(Error::UnsupportedFormat { found }),
    }
    let (a, b, c) = (bytes[12], bytes[13], bytes[14]);
    if (a, b, c) != char::UNICODE_VERSION {
        return Err(Error::UnicodeVersion { stored: (a, b, c) });
    }
    match bytes[15] {
        0 => Ok(Accents::Fold),
        1 => Ok(Accents::Keep),
        _ => Err(Error::Corrupt("an accent rule that does not exist")),
    }
}

/// The bytes a page takes in the file whatever the other pages are: its
/// rows and its texts. The lists come over it, and depend on all the pages.
pub(crate) fn size(page: &crate::store::Page) -> Option<usize> {
    let own = PAGE_ROW.checked_add(page.url.len())?;
    let own = own.checked_add(page.title.len())?;
    let passage = |sum: usize, p: &crate::store::Passage| {
        sum.checked_add(p.text.len())?
            .checked_add(4 + 8 + PLACE_ROW)
    };
    page.passages.iter().try_fold(own, passage)
}
