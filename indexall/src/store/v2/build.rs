//! From pages to the file's bytes. The same pages give the same file:
//! nothing here depends on the machine, the moment, or the order of a map
//! that is walked.

use super::head::{CHECK_AT, Head};
use super::num::{check, put};
use crate::store::Page;
use crate::{Accents, Error, words};
use std::collections::HashMap;

/// One word's lists, as they are being written.
#[derive(Default)]
struct List {
    /// The passages that hold it and how often, each as its distance from
    /// the one before.
    held: Vec<u8>,
    /// Where it is in each, each as its distance from the one before.
    places: Vec<u8>,
    last: u32,
    holding: u32,
}

#[derive(Default)]
struct Parts<'a> {
    pages: Vec<u8>,
    lengths: Vec<u8>,
    same: Vec<(u32, u32)>,
    places: Vec<u8>,
    texts: Vec<u8>,
    /// Looked up as the passages come, and walked only once sorted: its own
    /// order cannot reach the file.
    lists: HashMap<String, List>,
    /// Only looked up, never walked.
    first: HashMap<&'a str, u32>,
    total: u64,
}

fn narrow(n: usize) -> Result<u32, Error> {
    u32::try_from(n).map_err(|_| Error::Overflow)
}

impl<'a> Parts<'a> {
    fn page(&mut self, page: &'a Page, accents: Accents) -> Result<(), Error> {
        let (number, first) = (narrow(self.pages.len() / 96)?, narrow(self.same.len())?);
        self.pages.extend((self.texts.len() as u64).to_le_bytes());
        self.pages.extend(narrow(page.url.len())?.to_le_bytes());
        self.pages.extend(narrow(page.title.len())?.to_le_bytes());
        self.pages.extend(page.retrieved_at.to_le_bytes());
        self.pages.extend(page.page_sha256.as_bytes());
        self.pages.extend(first.to_le_bytes());
        self.pages
            .extend(narrow(page.passages.len())?.to_le_bytes());
        self.texts.extend(page.url.as_bytes());
        self.texts.extend(page.title.as_bytes());
        for passage in &page.passages {
            let i = narrow(self.same.len())?;
            self.places.extend(number.to_le_bytes());
            self.places.extend((self.texts.len() as u64).to_le_bytes());
            self.places
                .extend(narrow(passage.text.len())?.to_le_bytes());
            self.places.extend(passage.start.to_le_bytes());
            self.places.extend(passage.end.to_le_bytes());
            self.places.push(passage.preformatted as u8);
            self.texts.extend(passage.text.as_bytes());
            let at = *self.first.entry(&passage.text).or_insert(i);
            self.same.push((at, 0));
            self.same[at as usize].1 += 1;
            self.index(i, &words(&passage.text, accents))?;
        }
        Ok(())
    }

    /// Adds a passage's words to their lists.
    fn index(&mut self, passage: u32, found: &[String]) -> Result<(), Error> {
        self.lengths.extend(narrow(found.len())?.to_le_bytes());
        self.total += found.len() as u64;
        let mut at: Vec<(&str, u32)> = Vec::with_capacity(found.len());
        for (place, word) in found.iter().enumerate() {
            at.push((word, narrow(place)?));
        }
        at.sort_unstable();
        for same in at.chunk_by(|a, b| a.0 == b.0) {
            let list = match self.lists.get_mut(same[0].0) {
                Some(list) => list,
                None => self.lists.entry(same[0].0.to_string()).or_default(),
            };
            put(&mut list.held, passage - list.last);
            put(&mut list.held, same.len() as u32);
            let mut before = 0;
            for (_, place) in same {
                put(&mut list.places, place - before);
                before = *place;
            }
            (list.last, list.holding) = (passage, list.holding + 1);
        }
        Ok(())
    }

    /// The dictionary's rows, the words' letters and the lists.
    fn dictionary(&self) -> Result<[Vec<u8>; 3], Error> {
        let (mut rows, mut letters, mut lists) = (Vec::new(), Vec::new(), Vec::new());
        let mut sorted: Vec<(&String, &List)> = self.lists.iter().collect();
        sorted.sort_unstable_by_key(|(word, _)| *word);
        for (word, list) in sorted {
            rows.extend(narrow(letters.len())?.to_le_bytes());
            rows.extend(narrow(word.len())?.to_le_bytes());
            rows.extend((lists.len() as u64).to_le_bytes());
            rows.extend(list.holding.to_le_bytes());
            rows.extend(narrow(list.held.len())?.to_le_bytes());
            rows.extend(narrow(list.places.len())?.to_le_bytes());
            letters.extend(word.as_bytes());
            lists.extend(&list.held);
            lists.extend(&list.places);
        }
        Ok([rows, letters, lists])
    }

    fn same(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.same.len() * 8);
        for (first, _) in &self.same {
            out.extend(first.to_le_bytes());
            out.extend(self.same[*first as usize].1.to_le_bytes());
        }
        out
    }
}

/// The whole store as the bytes of a format-2 file.
pub(crate) fn encode(pages: &[&Page], accents: Accents) -> Result<Vec<u8>, Error> {
    let mut parts = Parts::default();
    for page in pages {
        parts.page(page, accents)?;
    }
    let [rows, letters, lists] = parts.dictionary()?;
    let same = parts.same();
    let body = [
        &parts.pages[..],
        &parts.lengths,
        &same,
        &parts.places,
        &rows,
        &letters,
        &lists,
        &parts.texts,
    ];
    let mut head = Head {
        accents,
        pages: pages.len() as u64,
        passages: parts.same.len() as u64,
        words: parts.lists.len() as u64,
        total: parts.total,
        check: 0,
        sizes: body.map(|part| part.len() as u64),
    };
    // The check covers the header too, read with nothing where it stands.
    let blank = head.bytes();
    let mut all = vec![&blank[..]];
    all.extend(body);
    head.check = check(&all);
    debug_assert_eq!(&head.bytes()[..CHECK_AT], &blank[..CHECK_AT]);
    let mut out = head.bytes().to_vec();
    body.iter().for_each(|part| out.extend(*part));
    Ok(out)
}
