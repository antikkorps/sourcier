//! A damaged file: whatever byte is changed and wherever the file is cut,
//! reading answers or refuses, never panics, and the full check refuses.

use super::head::{CHECK_AT, Part};
use super::num::check;
use super::tests::drawn;
use super::verify::verify;
use super::{Indexed, encode};
use crate::store::test_support::Rng;
use crate::store::{Each, Page};
use crate::{Accents, Error, Limits, Match, Query, Settings};

const ASKED: [&str; 5] = [
    "w0",
    "w1 w2 w40",
    "\"w0 w1\"",
    "\"w2 w2\" w3",
    "été nowhere",
];

/// Opens, searches every way and reads every page: the errors are told
/// apart from the panics by coming back at all.
fn read_everything(bytes: Vec<u8>) -> Result<(), Error> {
    let index = Indexed::memory(bytes, Limits::default())?;
    let mut first = Ok(());
    for (text, mode, each) in ASKED.iter().flat_map(|q| {
        [Match::Any, Match::All]
            .into_iter()
            .flat_map(move |m| [Each::Text, Each::Passage].map(|e| (q, m, e)))
    }) {
        let query = Query::parse(text, mode, &Settings::default()).unwrap();
        let hits = index.search(query.clauses(), mode == Match::All, 5, each);
        let shown = hits.and_then(|hits| {
            let one = |h: &crate::Hit| index.passage(h.passage as u32).map(|_| ());
            hits.iter().try_for_each(one)
        });
        first = first.and(shown);
    }
    first.and(index.pages().map(|_| ()))
}

fn small() -> Vec<u8> {
    let pages = drawn(&mut Rng::new(11));
    let live: Vec<&Page> = pages.iter().take(3).collect();
    encode(&live, Accents::Fold).unwrap()
}

#[test]
fn the_file_as_written_reads_without_an_error() {
    assert_eq!(read_everything(small()), Ok(()));
}

#[test]
fn no_changed_byte_makes_a_read_panic_and_the_full_check_refuses_each() {
    let good = small();
    let mut refused = 0;
    for at in 0..good.len() {
        for change in [0x01, 0x80, 0xff] {
            let mut bad = good.clone();
            bad[at] ^= change;
            refused += usize::from(read_everything(bad.clone()).is_err());
            let checked = verify(bad, &Limits::default());
            assert!(checked.is_err(), "byte {at} changed by {change:#x} passes");
        }
    }
    // Most changes are seen by a plain read too; those inside a text or a
    // count that stays plausible are what the full check is for.
    assert!(
        refused > good.len(),
        "{refused} changes of {} refused",
        3 * good.len()
    );
}

#[test]
fn no_cut_makes_a_read_panic_and_every_cut_is_refused_at_opening() {
    let good = small();
    for len in 0..good.len() {
        let cut = good[..len].to_vec();
        assert!(
            Indexed::memory(cut.clone(), Limits::default()).is_err(),
            "cut at {len}"
        );
        assert!(verify(cut, &Limits::default()).is_err(), "cut at {len}");
    }
}

#[test]
fn a_file_longer_than_its_content_is_refused_at_opening() {
    let mut long = small();
    long.push(0);
    let opened = Indexed::memory(long, Limits::default()).map(|_| ());
    let want = Error::Corrupt("the file does not end where its content does");
    assert_eq!(opened, Err(want));
}

/// Writes the check value a writer would give these bytes: what is left to
/// refuse them is that the lists do not say what the texts do.
fn stamped(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes[CHECK_AT..CHECK_AT + 8].fill(0);
    let value = check(&[&bytes]);
    bytes[CHECK_AT..CHECK_AT + 8].copy_from_slice(&value.to_le_bytes());
    bytes
}

#[test]
fn lists_that_do_not_say_what_the_texts_do_are_refused_whatever_the_check_value() {
    let good = small();
    assert!(verify(stamped(good.clone()), &Limits::default()).is_ok());
    let head = Indexed::memory(good.clone(), Limits::default())
        .unwrap()
        .head;
    // The counts of the header, then every section drawn from the texts.
    let mut derived: Vec<usize> = (32..CHECK_AT).collect();
    for part in [
        Part::Lengths,
        Part::Same,
        Part::Words,
        Part::Letters,
        Part::Lists,
    ] {
        let start = head.start(part) as usize;
        derived.extend(start..start + head.sizes[part as usize] as usize);
    }
    assert!(
        derived.len() > 500,
        "{} bytes drawn from the texts",
        derived.len()
    );
    for at in derived {
        for change in [0x01, 0x80, 0xff] {
            let mut bad = good.clone();
            bad[at] ^= change;
            let checked = verify(stamped(bad), &Limits::default());
            assert!(checked.is_err(), "byte {at} changed by {change:#x} passes");
        }
    }
}

#[test]
fn a_change_inside_a_text_is_seen_by_the_check_value_and_by_nothing_else() {
    let good = small();
    let head = Indexed::memory(good.clone(), Limits::default())
        .unwrap()
        .head;
    let texts = head.start(Part::Texts) as usize;
    let space = texts + good[texts..].iter().rposition(|b| *b == b' ').unwrap();
    let mut bad = good.clone();
    bad[space] = b'!';
    // The words are the same, so the lists still say what the texts do.
    assert_eq!(read_everything(bad.clone()), Ok(()));
    let written = Error::Corrupt("the file is not what was written");
    assert_eq!(verify(bad.clone(), &Limits::default()).err(), Some(written));
    assert!(verify(stamped(bad), &Limits::default()).is_ok());
}
