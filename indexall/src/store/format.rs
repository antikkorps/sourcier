//! The file's bytes. Fixed-width little-endian numbers and raw UTF-8, in
//! reading order, nothing that depends on the machine or the moment: the
//! same pages give the same file.

use super::{Page, Passage};
use crate::{Accents, Error, Limits};

const MAGIC: &[u8; 8] = b"indexall";
const FORMAT: u32 = 1;
const SHA_HEX: usize = 64;

fn put(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
}

/// The whole store as bytes, refused when over the limit.
pub(crate) fn encode(pages: &[Page], accents: Accents, limits: &Limits) -> Result<Vec<u8>, Error> {
    let mut out = Vec::from(MAGIC);
    out.extend(FORMAT.to_le_bytes());
    let (a, b, c) = char::UNICODE_VERSION;
    out.extend([a, b, c, accents as u8]);
    out.extend((pages.len() as u64).to_le_bytes());
    out.extend((pages.iter().map(|p| p.passages.len() as u64).sum::<u64>()).to_le_bytes());
    for page in pages {
        put(&mut out, &page.url);
        put(&mut out, &page.title);
        out.extend(page.retrieved_at.to_le_bytes());
        out.extend(page.page_sha256.as_bytes());
        out.extend((page.passages.len() as u32).to_le_bytes());
        for p in &page.passages {
            out.extend([p.start.to_le_bytes(), p.end.to_le_bytes()].concat());
            out.push(p.preformatted as u8);
            put(&mut out, &p.text);
        }
    }
    match out.len() > limits.store_bytes {
        true => Err(Error::StoreTooLarge {
            limit: limits.store_bytes,
            bytes: out.len(),
        }),
        false => Ok(out),
    }
}

/// A cursor over the file: every read says how many bytes it needs first.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if n > self.0.len() {
            return Err(Error::Corrupt("the file ends before its content does"));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("take returned N bytes"))
    }
    fn u32(&mut self) -> Result<usize, Error> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }
    fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    /// A length checked against its limit before a byte is read.
    fn text(&mut self, limit: usize, over: fn(usize, usize) -> Error) -> Result<String, Error> {
        let len = self.u32()?;
        if len > limit {
            return Err(over(limit, len));
        }
        let bytes = self.take(len)?.to_vec();
        String::from_utf8(bytes).map_err(|_| Error::Corrupt("a text is not UTF-8"))
    }
}

fn header(r: &mut Reader, limits: &Limits) -> Result<(Accents, u64, u64), Error> {
    if r.take(MAGIC.len()).ok() != Some(MAGIC) {
        return Err(Error::Corrupt("not a file of this store"));
    }
    match r.u32()? as u32 {
        FORMAT => {}
        found => return Err(Error::UnsupportedFormat { found }),
    }
    let [a, b, c, accents] = r.array()?;
    if (a, b, c) != char::UNICODE_VERSION {
        return Err(Error::UnicodeVersion { stored: (a, b, c) });
    }
    let accents = match accents {
        0 => Accents::Fold,
        1 => Accents::Keep,
        _ => return Err(Error::Corrupt("an accent rule that does not exist")),
    };
    let (pages, passages) = (r.u64()?, r.u64()?);
    if passages > limits.passages as u64 {
        return Err(Error::TooManyPassages {
            limit: limits.passages,
            passages: passages as usize,
        });
    }
    Ok((accents, pages, passages))
}

fn passage(r: &mut Reader, limits: &Limits, index: usize) -> Result<Passage, Error> {
    let (start, end) = (r.u64()?, r.u64()?);
    let preformatted = match r.array()? {
        [0] => false,
        [1] => true,
        _ => return Err(Error::Corrupt("a flag that is neither yes nor no")),
    };
    let over = |limit, bytes| Error::PassageTooLong {
        limit,
        bytes,
        passage: 0,
    };
    let text = r.text(limits.passage_bytes, over).map_err(|e| match e {
        Error::PassageTooLong { limit, bytes, .. } => Error::PassageTooLong {
            limit,
            bytes,
            passage: index,
        },
        other => other,
    })?;
    Ok(Passage {
        text,
        start,
        end,
        preformatted,
    })
}

fn page(r: &mut Reader, limits: &Limits, read: &mut usize, announced: u64) -> Result<Page, Error> {
    let url = r.text(limits.url_bytes, |limit, bytes| Error::UrlTooLong {
        limit,
        bytes,
    })?;
    let title = r.text(limits.title_bytes, |limit, bytes| Error::TitleTooLong {
        limit,
        bytes,
    })?;
    let retrieved_at = i64::from_le_bytes(r.array()?);
    let sha = String::from_utf8(r.take(SHA_HEX)?.to_vec());
    let page_sha256 = sha.map_err(|_| Error::Corrupt("a digest is not text"))?;
    let count = r.u32()?;
    if (*read + count) as u64 > announced {
        return Err(Error::Corrupt("more passages than the file announces"));
    }
    let mut passages = Vec::with_capacity(count);
    for _ in 0..count {
        passages.push(passage(r, limits, *read)?);
        *read += 1;
    }
    Ok(Page {
        url,
        title,
        retrieved_at,
        page_sha256,
        passages,
    })
}

/// The pages of a file and its accent rule, or why it cannot be read.
pub(crate) fn decode(bytes: &[u8], limits: &Limits) -> Result<(Vec<Page>, Accents), Error> {
    let mut r = Reader(bytes);
    let (accents, count, announced) = header(&mut r, limits)?;
    let (mut pages, mut read) = (Vec::new(), 0);
    for _ in 0..count {
        pages.push(page(&mut r, limits, &mut read, announced)?);
    }
    if !r.0.is_empty() || read as u64 != announced {
        return Err(Error::Corrupt(
            "the file does not end where its content does",
        ));
    }
    Ok((pages, accents))
}
