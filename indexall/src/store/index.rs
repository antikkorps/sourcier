//! An experiment (#87): what a search needs, written once at commit and read
//! on demand, where `Scan::open` reads the whole store and splits every
//! passage into words again.
//!
//! One file beside the store, little-endian, in five parts: a header with the
//! counts every score needs; a dictionary, sorted, each word with where its
//! list is; per word, the passages that hold it and how often; per passage,
//! its length in words, its group of same texts, its page and where its text
//! is; the texts and the pages' addresses. A search reads the header, the
//! dictionary and the passages' table when the file is opened, then only the
//! lists of its words and the texts of what it shows.
//!
//! The scores are `rank`'s, to the billionth: the same counts go into the
//! same whole-number formula (crate::score). `tests/index.rs` compares the
//! two on stores drawn at random. Not a format to keep: nothing here is
//! checked against a damaged file beyond what a read needs.

use super::Page;
use crate::score::{idf, part};
use crate::{Accents, Error, Match, Query, Settings, words};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAGIC: &[u8; 8] = b"IDXALL01";
const ROW: usize = 32; // one passage of the table

fn put32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}
fn put64(out: &mut Vec<u8>, n: u64) {
    out.extend_from_slice(&n.to_le_bytes());
}
fn get32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn get64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}

/// The index of `pages`, as the bytes of its file.
pub fn build(pages: &[&Page], accents: Accents) -> Vec<u8> {
    let mut lists: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
    let (mut rows, mut texts, mut urls) = (Vec::new(), Vec::new(), Vec::new());
    let mut first: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut same, mut total) = (Vec::new(), 0_u64);
    for (p, page) in pages.iter().enumerate() {
        let url_at = urls.len() as u64;
        urls.extend_from_slice(page.url.as_bytes());
        for passage in &page.passages {
            let i = same.len() as u32;
            let at = *first.entry(&passage.text).or_insert(i);
            same.push((at, 0_u32));
            same[at as usize].1 += 1;
            let found = words(&passage.text, accents);
            total += found.len() as u64;
            let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
            found
                .iter()
                .for_each(|w| *counts.entry(w).or_insert(0) += 1);
            for (word, f) in counts {
                lists.entry(word.to_string()).or_default().push((i, f));
            }
            rows.push((
                found.len() as u32,
                p as u32,
                texts.len() as u64,
                passage.text.len() as u32,
                passage.start,
                url_at,
                page.url.len() as u32,
            ));
            texts.extend_from_slice(passage.text.as_bytes());
        }
    }
    encode(&lists, &rows, &same, total, (&texts, &urls))
}

type Row = (u32, u32, u64, u32, u64, u64, u32);

fn encode(
    lists: &BTreeMap<String, Vec<(u32, u32)>>,
    rows: &[Row],
    same: &[(u32, u32)],
    total: u64,
    (texts, urls): (&[u8], &[u8]),
) -> Vec<u8> {
    let (mut dict, mut posts) = (Vec::new(), Vec::new());
    for (word, list) in lists {
        put32(&mut dict, word.len() as u32);
        dict.extend_from_slice(word.as_bytes());
        put64(&mut dict, posts.len() as u64);
        put32(&mut dict, list.len() as u32);
        for (passage, f) in list {
            put32(&mut posts, *passage);
            put32(&mut posts, *f);
        }
    }
    let mut table = Vec::with_capacity(rows.len() * ROW);
    for (row, (first, count)) in rows.iter().zip(same) {
        let (len, page, text_at, text_len, start, url_at, url_len) = *row;
        for n in [
            len,
            *first,
            same[*first as usize].1.max(*count),
            page,
            text_len,
            url_len,
        ] {
            put32(&mut table, n);
        }
        put64(&mut table, text_at);
        let _ = (start, url_at);
    }
    let mut out = MAGIC.to_vec();
    put32(&mut out, rows.len() as u32);
    put32(&mut out, lists.len() as u32);
    put64(&mut out, total);
    for part in [&dict[..], &table[..], &posts[..], texts, urls] {
        put64(&mut out, part.len() as u64);
    }
    // Where each passage's page address is, and its place in the page.
    let mut places = Vec::with_capacity(rows.len() * 16);
    for row in rows {
        put64(&mut places, row.5);
        put64(&mut places, row.4);
    }
    put64(&mut out, places.len() as u64);
    for part in [&dict[..], &table[..], &posts[..], texts, urls, &places[..]] {
        out.extend_from_slice(part);
    }
    out
}

/// A passage found through the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed {
    pub url: String,
    pub text: String,
    pub start: u64,
    pub score: u64,
    pub also: usize,
}

/// An index opened: its dictionary and its passages' table read, nothing else.
pub struct IndexedScan {
    file: File,
    settings: Settings,
    passages: u64,
    total: u64,
    /// Each word with where its list is and how many passages hold it.
    words: Vec<(String, u64, u32)>,
    table: Vec<u8>,
    /// Where the lists, the texts, the addresses and the places start.
    at: [u64; 4],
}

impl IndexedScan {
    pub fn open(path: &Path, settings: Settings) -> Result<Self, Error> {
        let io = |doing| {
            move |e: std::io::Error| Error::Io {
                doing,
                kind: e.kind(),
            }
        };
        let mut file = File::open(path).map_err(io("opening the index"))?;
        let mut head = [0_u8; 72];
        file.read_exact(&mut head)
            .map_err(io("reading the index"))?;
        if &head[..8] != MAGIC {
            return Err(Error::Corrupt("the index does not start as one"));
        }
        let sizes: Vec<u64> = (0..6).map(|k| get64(&head, 24 + 8 * k)).collect();
        let mut front = vec![0_u8; (sizes[0] + sizes[1]) as usize];
        file.read_exact(&mut front)
            .map_err(io("reading the index"))?;
        let table = front.split_off(sizes[0] as usize);
        let lists = 72 + sizes[0] + sizes[1];
        let at = [
            lists,
            lists + sizes[2],
            lists + sizes[2] + sizes[3],
            lists + sizes[2] + sizes[3] + sizes[4],
        ];
        Ok(Self {
            file,
            settings,
            passages: u64::from(get32(&head, 8)),
            total: get64(&head, 16),
            words: dictionary(&front, get32(&head, 12) as usize),
            table,
            at,
        })
    }

    fn read(&self, at: u64, len: usize) -> Result<Vec<u8>, Error> {
        let io = |e: std::io::Error| Error::Io {
            doing: "reading the index",
            kind: e.kind(),
        };
        let mut bytes = vec![0_u8; len];
        let mut file = &self.file;
        file.seek(SeekFrom::Start(at)).map_err(io)?;
        file.read_exact(&mut bytes).map_err(io)?;
        Ok(bytes)
    }

    /// The passages that hold `word`, each with how often.
    fn list(&self, word: &str) -> Result<Vec<(u32, u32)>, Error> {
        let Ok(k) = self
            .words
            .binary_search_by(|(w, _, _)| w.as_str().cmp(word))
        else {
            return Ok(Vec::new());
        };
        let (_, at, holding) = &self.words[k];
        let bytes = self.read(self.at[0] + at, *holding as usize * 8)?;
        Ok(bytes
            .chunks_exact(8)
            .map(|c| (get32(c, 0), get32(c, 4)))
            .collect())
    }

    fn row(&self, passage: u32, field: usize) -> u32 {
        get32(&self.table, passage as usize * ROW + 4 * field)
    }

    fn text(&self, passage: u32) -> Result<String, Error> {
        let at = get64(&self.table, passage as usize * ROW + 24);
        let bytes = self.read(self.at[1] + at, self.row(passage, 4) as usize)?;
        String::from_utf8(bytes).map_err(|_| Error::Corrupt("a text of the index is not UTF-8"))
    }

    /// The texts of these passages, in reading order: one read from the
    /// first to the last, where one read each would be thousands of them.
    fn texts(&self, held: &[(u32, u32)]) -> Result<Vec<String>, Error> {
        let (Some(first), Some(last)) = (held.first(), held.last()) else {
            return Ok(Vec::new());
        };
        let place = |p: u32| get64(&self.table, p as usize * ROW + 24);
        let (from, to) = (
            place(first.0),
            place(last.0) + u64::from(self.row(last.0, 4)),
        );
        let span = self.read(self.at[1] + from, (to - from) as usize)?;
        let text = |(p, _): &(u32, u32)| {
            let at = (place(*p) - from) as usize;
            String::from_utf8_lossy(&span[at..at + self.row(*p, 4) as usize]).into_owned()
        };
        Ok(held.iter().map(text).collect())
    }

    /// Per clause, the passages that hold it and how often, in reading order.
    fn clause(&self, clause: &[String]) -> Result<Vec<(u32, u32)>, Error> {
        let Some((head, rest)) = clause.split_first() else {
            return Ok(Vec::new());
        };
        let mut held = self.list(head)?;
        if rest.is_empty() {
            return Ok(held);
        }
        // A phrase: where every one of its words is, then the text itself.
        for word in rest {
            let other: Vec<u32> = self.list(word)?.into_iter().map(|(p, _)| p).collect();
            held.retain(|(p, _)| other.binary_search(p).is_ok());
        }
        let texts = self.texts(&held)?;
        let mut found = Vec::new();
        for ((passage, _), text) in held.iter().zip(texts) {
            let read = words(&text, self.settings.accents);
            let f = read.windows(clause.len()).filter(|w| *w == clause).count() as u32;
            if f > 0 {
                found.push((*passage, f));
            }
        }
        Ok(found)
    }

    /// The best `hits` for `text`, best first, as `Scan::search_texts` gives
    /// them: one per distinct text unless `every`.
    pub fn search(
        &self,
        text: &str,
        mode: Match,
        hits: usize,
        every: bool,
    ) -> Result<Vec<Indexed>, Error> {
        let query = Query::parse(text, mode, &self.settings)?;
        crate::rank::check_hits(hits, &self.settings)?;
        let clauses = query.clauses();
        // What each clause holds, as (passage, clause, how often), then in
        // reading order: a passage's clauses come together, and nothing is
        // kept per passage of the store.
        let (mut held, mut weights) = (Vec::new(), Vec::new());
        for (k, clause) in clauses.iter().enumerate() {
            let list = self.clause(clause)?;
            weights.push(idf(self.passages, list.len() as u64)?);
            held.extend(
                list.into_iter()
                    .map(|(passage, f)| (passage, k, u64::from(f))),
            );
        }
        if clauses.len() > 1 {
            held.sort_unstable();
        }
        let mut best: Vec<(u64, u32)> = Vec::new();
        for group in held.chunk_by(|a, b| a.0 == b.0) {
            let passage = group[0].0;
            let shown = every || self.row(passage, 1) == passage;
            if !shown || (mode == Match::All && group.len() < clauses.len()) {
                continue;
            }
            let len = u64::from(self.row(passage, 0));
            let mut sum = 0_u64;
            for (_, k, f) in group {
                let part = part(weights[*k], *f, len, self.total, self.passages)?;
                sum = sum.checked_add(part).ok_or(Error::Overflow)?;
            }
            // Passages come in reading order: at equal scores the one
            // already kept stays ahead, as in the scan.
            let at = best.partition_point(|kept| kept.0 >= sum);
            if at < hits {
                best.insert(at, (sum, passage));
                best.truncate(hits);
            }
        }
        best.into_iter()
            .map(|(score, passage)| self.found(passage, score))
            .collect()
    }

    fn found(&self, passage: u32, score: u64) -> Result<Indexed, Error> {
        let place = self.read(self.at[3] + u64::from(passage) * 16, 16)?;
        let url = self.read(self.at[2] + get64(&place, 0), self.row(passage, 5) as usize)?;
        Ok(Indexed {
            url: String::from_utf8(url).map_err(|_| Error::Corrupt("an address is not UTF-8"))?,
            text: self.text(passage)?,
            start: get64(&place, 8),
            score,
            also: self.row(passage, 2) as usize - 1,
        })
    }
}

fn dictionary(bytes: &[u8], count: usize) -> Vec<(String, u64, u32)> {
    let (mut found, mut at) = (Vec::with_capacity(count), 0);
    for _ in 0..count {
        let len = get32(bytes, at) as usize;
        let word = String::from_utf8_lossy(&bytes[at + 4..at + 4 + len]).into_owned();
        found.push((
            word,
            get64(bytes, at + 4 + len),
            get32(bytes, at + 12 + len),
        ));
        at += 16 + len;
    }
    found
}

/// Writes the index of the store committed in `dir` beside it, whole or
/// not at all: under another name first, then renamed.
pub fn write(dir: &Path, limits: crate::Limits) -> Result<std::path::PathBuf, Error> {
    let io = |doing| {
        move |e: std::io::Error| Error::Io {
            doing,
            kind: e.kind(),
        }
    };
    let scan = super::Scan::open(dir, limits)?;
    let pages: Vec<&Page> = scan.pages().iter().collect();
    let (path, scratch) = (dir.join("passages.idx"), dir.join("passages.idx.tmp"));
    std::fs::write(&scratch, build(&pages, scan.accents())).map_err(io("writing the index"))?;
    std::fs::rename(&scratch, &path).map_err(io("publishing the index"))?;
    Ok(path)
}
