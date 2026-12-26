//! A format-2 file opened: its header checked, then rows, lists and texts
//! read when asked, each within its section.

use super::at::Bytes;
use super::head::{HEAD, Head, Part, WORD_ROW};
use super::num::{le32, le64};
use crate::store::file::io;
use crate::{Error, Limits};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fs::File;
use std::sync::OnceLock;

pub(crate) struct Indexed {
    bytes: Bytes,
    /// The file's size.
    len: u64,
    pub(crate) head: Head,
    pub(crate) limits: Limits,
    lengths: OnceLock<Vec<u8>>,
    same: OnceLock<Vec<u8>>,
}

/// A word's row of the dictionary.
pub(crate) struct Word {
    /// How many passages hold it.
    pub holding: u32,
    at: u64,
    held: u32,
    places: u32,
}

impl Word {
    /// What reading its lists costs: the passages that hold it and, when
    /// its places are read too, their bytes.
    pub(crate) fn work(&self, places: bool) -> u64 {
        u64::from(self.holding) + u64::from(self.places) * u64::from(places)
    }
}

impl Indexed {
    fn new(bytes: Bytes, len: u64, limits: Limits) -> Result<Self, Error> {
        if len > limits.store_bytes as u64 {
            return Err(Error::StoreTooLarge {
                limit: limits.store_bytes,
                bytes: len as usize,
            });
        }
        let start = bytes.read(0, HEAD.min(len as usize))?;
        let head = Head::parse(&start, len, &limits)?;
        drop(start);
        let (lengths, same) = (OnceLock::new(), OnceLock::new());
        Ok(Self {
            bytes,
            len,
            head,
            limits,
            lengths,
            same,
        })
    }

    /// A file read piece by piece: what is committed after does not change
    /// it, since a commit replaces the file and never writes in it.
    pub(crate) fn open(file: File, limits: Limits) -> Result<Self, Error> {
        let len = file.metadata().map_err(io("looking at the store"))?.len();
        Self::new(Bytes::File(file), len, limits)
    }

    /// A file already read whole.
    pub(crate) fn memory(all: Vec<u8>, limits: Limits) -> Result<Self, Error> {
        let len = all.len() as u64;
        Self::new(Bytes::Memory(all), len, limits)
    }

    /// The whole file, as it was when it was opened.
    pub(crate) fn all(&self) -> Result<Vec<u8>, Error> {
        Ok(self.bytes.read(0, self.len as usize)?.into_owned())
    }

    pub(super) fn read(&self, part: Part, at: u64, len: usize) -> Result<Cow<'_, [u8]>, Error> {
        let size = self.head.sizes[part as usize];
        match at.checked_add(len as u64) {
            Some(end) if end <= size => self.bytes.read(self.head.start(part) + at, len),
            _ => Err(Error::Corrupt("a row points outside its section")),
        }
    }

    /// A column of the passages, read once, at the first search that needs it.
    fn column<'a>(&'a self, part: Part, kept: &'a OnceLock<Vec<u8>>) -> Result<&'a [u8], Error> {
        if let Some(bytes) = kept.get() {
            return Ok(bytes);
        }
        let size = self.head.sizes[part as usize] as usize;
        let bytes = self.read(part, 0, size)?.into_owned();
        Ok(kept.get_or_init(|| bytes))
    }

    pub(crate) fn known(&self, passage: u32) -> Result<usize, Error> {
        match u64::from(passage) < self.head.passages {
            true => Ok(passage as usize),
            false => Err(Error::Corrupt(
                "a list names a passage the store does not hold",
            )),
        }
    }

    /// A passage's number of words.
    pub(crate) fn length(&self, passage: u32) -> Result<u64, Error> {
        let at = self.known(passage)? * 4;
        Ok(u64::from(le32(
            self.column(Part::Lengths, &self.lengths)?,
            at,
        )))
    }

    /// The first passage with this one's text, and how many hold it.
    pub(crate) fn same(&self, passage: u32) -> Result<(u32, u32), Error> {
        let at = self.known(passage)? * 8;
        let column = self.column(Part::Same, &self.same)?;
        Ok((le32(column, at), le32(column, at + 4)))
    }

    /// The dictionary's row of `word`, if the store holds it: the rows are
    /// sorted, so a few of them are read, not the dictionary.
    pub(crate) fn find(&self, word: &str) -> Result<Option<Word>, Error> {
        let (mut low, mut high) = (0, self.head.words);
        while low < high {
            let middle = low + (high - low) / 2;
            let row = self.read(Part::Words, middle * WORD_ROW as u64, WORD_ROW)?;
            let (at, len) = (u64::from(le32(&row, 0)), le32(&row, 4) as usize);
            // One byte past the word asked is enough to tell a longer one
            // apart: a row cannot make a lookup read more than it compares.
            let letters = self.read(Part::Letters, at, len.min(word.len() + 1))?;
            match letters.as_ref().cmp(word.as_bytes()) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return self.word(&row).map(Some),
            }
        }
        Ok(None)
    }

    fn word(&self, row: &[u8]) -> Result<Word, Error> {
        let holding = le32(row, 16);
        // What is reserved for a list is bounded by this number.
        if u64::from(holding) > self.head.passages {
            return Err(Error::Corrupt(
                "a word is held by more passages than the store has",
            ));
        }
        // Each passage of a list is two numbers of one to five bytes: a
        // row that says otherwise would have a search read what the time
        // rule did not count.
        let (held, entries) = (u64::from(le32(row, 20)), u64::from(holding));
        if held < 2 * entries || held > 10 * entries {
            return Err(Error::Corrupt(
                "a word's list is not the size of what it holds",
            ));
        }
        Ok(Word {
            holding,
            at: le64(row, 8),
            held: held as u32,
            places: le32(row, 24),
        })
    }

    /// The bytes of a word's two lists: who holds it, then where.
    pub(crate) fn lists(&self, word: &Word, places: bool) -> Result<Cow<'_, [u8]>, Error> {
        match places {
            false => self.read(Part::Lists, word.at, word.held as usize),
            true => {
                let at = word.at.checked_add(u64::from(word.held));
                let at = at.ok_or(Error::Corrupt("a row points outside its section"))?;
                self.read(Part::Lists, at, word.places as usize)
            }
        }
    }
}
