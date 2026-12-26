//! A file in format 1, as stores written before format 2 hold it: what is
//! impossible in it is refused by the reader and by the writer alike, and
//! nothing it announces is reserved before it is checked.

use super::test_support::{TestDir, committed_v1, dir};
use crate::{Error, Limits, Page, Passage, Scan, Settings, Writer};

/// A page whose passages follow each other, one byte apart.
fn page(url: &str, texts: &[&str]) -> Page {
    let mut at = 0;
    let passage = |t: &&str| {
        let (start, end) = (at, at + t.len() as u64);
        at = end + 1;
        Passage {
            text: t.to_string(),
            start,
            end,
            preformatted: false,
        }
    };
    Page {
        url: url.into(),
        title: format!("Title of {url}"),
        retrieved_at: 1_700_000_000,
        page_sha256: "0123456789abcdef".repeat(4),
        passages: texts.iter().map(passage).collect(),
    }
}

fn committed(pages: &[Page]) -> TestDir {
    let d = dir();
    committed_v1(&d, pages);
    d
}

#[test]
fn a_file_lying_about_its_counts_is_refused_before_anything_is_reserved() {
    let d = committed(&[page("https://a.test/", &["one", "two"])]);
    let file = d.join("passages.bin");
    let good = std::fs::read(&file).unwrap();
    let with = |at: usize, bytes: &[u8]| {
        let mut b = good.clone();
        b[at..at + bytes.len()].copy_from_slice(bytes);
        std::fs::write(&file, b).unwrap();
        Scan::open(&d, Limits::default()).err()
    };
    // The header's count of passages, one more and one less than the file holds.
    assert!(matches!(
        with(24, &3_u64.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
    assert!(matches!(
        with(24, &1_u64.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
    // A page announcing four thousand million passages: refused, not allocated.
    let count = 32 + 4 + "https://a.test/".len() + 4 + "Title of https://a.test/".len() + 8 + 64;
    assert_eq!(good[count..count + 4], 2_u32.to_le_bytes());
    assert!(matches!(
        with(count, &u32::MAX.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
}

#[test]
fn a_file_well_formed_and_impossible_is_refused_by_the_reader_and_by_the_writer() {
    let d = committed(&[page("a", &["one"]), page("b", &["two"])]);
    let file = d.join("passages.bin");
    let good = std::fs::read(&file).unwrap();
    let at = |needle: &[u8]| {
        good.windows(needle.len())
            .position(|w| w == needle)
            .unwrap()
    };
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = good.clone();
        change(&mut bytes);
        std::fs::write(&file, bytes).unwrap();
        let scan = matches!(
            Scan::open(&d, Limits::default()).err(),
            Some(Error::Corrupt(_))
        );
        let writer = matches!(
            Writer::open(&d, &Settings::default()).err(),
            Some(Error::Corrupt(_))
        );
        (scan, writer)
    };
    // The second page given the first one's URL: a removal would leave one behind.
    let second_url = at(b"\x01\0\0\0b") + 4;
    assert_eq!(refused(&|b| b[second_url] = b'a'), (true, true));
    // And said for what it is: one message a fault, not two faults in one (#76).
    let twice = Some(Error::Corrupt("a page kept twice"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), twice);
    // A digest that is not hexadecimal.
    let digest = at(b"0123456789abcdef");
    assert_eq!(refused(&|b| b[digest] = b'g'), (true, true));
    // A passage whose offsets do not span its text, and one flagged neither yes nor no.
    let passage = at(b"\x03\0\0\0one") - 17;
    assert_eq!(good[passage + 8..passage + 16], 3_u64.to_le_bytes());
    assert_eq!(refused(&|b| b[passage + 8] = 2), (true, true));
    assert_eq!(refused(&|b| b[passage + 16] = 2), (true, true));
    assert_eq!(refused(&|_| ()), (false, false));
    // A page kept with no passage at all.
    let d = committed(&[page("a", &["one"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    let count = bytes
        .windows(7)
        .position(|w| w == b"\x03\0\0\0one")
        .unwrap()
        - 17
        - 4;
    assert_eq!(bytes[count..count + 4], 1_u32.to_le_bytes());
    bytes.truncate(count);
    bytes.extend(0_u32.to_le_bytes());
    bytes[24..32].copy_from_slice(&0_u64.to_le_bytes());
    std::fs::write(&file, bytes).unwrap();
    // One page against a total of no passage: refused on the counts, before the page is read.
    let counts = Some(Error::Corrupt("more pages than passages"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), counts);
    assert_eq!(Writer::open(&d, &Settings::default()).err(), counts);
}

#[test]
fn a_group_of_passages_over_what_the_file_announces_is_refused_before_it_is_read() {
    let d = committed(&[page("a", &["x", "y"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    // The file says one passage in all, the page says two, and the second is malformed.
    bytes[24..32].copy_from_slice(&1_u64.to_le_bytes());
    let flag = bytes.len() - (4 + 1) - 1;
    assert_eq!(bytes[flag], 0);
    bytes[flag] = 2;
    std::fs::write(&file, bytes).unwrap();
    let limits = Limits {
        passages: 1,
        ..Limits::default()
    };
    let counted = Some(Error::Corrupt(
        "a page holds more passages than the file announces",
    ));
    assert_eq!(Scan::open(&d, limits).err(), counted);
    assert_eq!(
        Writer::open(
            &d,
            &Settings {
                limits,
                ..Settings::default()
            }
        )
        .err(),
        counted
    );
    // What counts is what is left of the total once the pages before are read.
    let d = committed(&[page("a", &["x"]), page("b", &["y", "z"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[24..32].copy_from_slice(&2_u64.to_le_bytes());
    let flag = bytes.len() - (4 + 1) - 1;
    bytes[flag] = 2;
    std::fs::write(&file, bytes).unwrap();
    assert_eq!(Scan::open(&d, Limits::default()).err(), counted);
    // More pages than passages cannot be: every page kept has one at least.
    let d = committed(&[page("a", &["x"]), page("b", &["y"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[24..32].copy_from_slice(&1_u64.to_le_bytes());
    std::fs::write(&file, bytes).unwrap();
    let pages = Some(Error::Corrupt("more pages than passages"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), pages);
}

#[test]
fn a_store_in_format_1_costs_every_word_of_its_passages_whatever_is_asked() {
    let d = committed(&[page("a", &["one two", "three"])]);
    let asked = |work: usize| {
        let limits = Limits {
            work,
            ..Limits::default()
        };
        let scan = Scan::open(&d, limits).unwrap();
        scan.search("nowhere", crate::Match::Any, 3)
            .map(|f| f.len())
    };
    assert_eq!(asked(2), Err(Error::TooMuchWork { limit: 2, work: 3 }));
    assert_eq!(asked(3), Ok(0));
    // The query's own limits and the hits are said first, here too.
    let limits = Limits {
        work: 2,
        query_words: 1,
        ..Limits::default()
    };
    let scan = Scan::open(&d, limits).unwrap();
    let words = Error::TooManyWords { limit: 1, words: 2 };
    assert_eq!(
        scan.search("one two", crate::Match::Any, 3).err(),
        Some(words)
    );
    let hits = scan.search("one", crate::Match::Any, 0).err();
    assert!(
        matches!(hits, Some(Error::HitsOutOfRange { .. })),
        "{hits:?}"
    );
}
