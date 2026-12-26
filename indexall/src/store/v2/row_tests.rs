//! Rows and lists that say what cannot be: each is refused by name, and
//! none makes a reader reserve what the file does not hold.

use super::head::Part;
use super::num::{Short, put};
use super::{Indexed, encode};
use crate::store::test_support::page;
use crate::store::{Each, Page};
use crate::{Accents, Error, Limits};

/// Two pages of one passage, both the one word "one": the lists are six
/// bytes, who holds it (0 once, the next once) then where (0 and 0).
pub(super) fn twice() -> (Vec<u8>, Indexed) {
    let pages = [page("a", "one"), page("b", "one")];
    let live: Vec<&Page> = pages.iter().collect();
    let bytes = encode(&live, Accents::Fold).unwrap();
    let index = Indexed::memory(bytes.clone(), Limits::default()).unwrap();
    (bytes, index)
}

pub(super) fn changed(part: Part, at: usize, to: &[u8]) -> Indexed {
    let (mut bytes, index) = twice();
    let at = index.head.start(part) as usize + at;
    bytes[at..at + to.len()].copy_from_slice(to);
    Indexed::memory(bytes, Limits::default()).unwrap()
}

pub(super) fn searched(index: &Indexed) -> Result<usize, Error> {
    let found = index.search(&[vec!["one".to_string()]], false, 5, Each::Passage)?;
    Ok(found.len())
}

#[test]
fn the_file_as_written_holds_the_lists_this_test_changes() {
    let (bytes, index) = twice();
    let lists = index.head.start(Part::Lists) as usize;
    assert_eq!(bytes[lists..lists + 6], [0, 1, 1, 1, 0, 0]);
    assert_eq!(searched(&index), Ok(2));
}

#[test]
fn a_list_that_holds_a_passage_twice_or_not_at_all_is_refused() {
    let wrong = Err(Error::Corrupt("a list holds a passage twice or not at all"));
    assert_eq!(searched(&changed(Part::Lists, 2, &[0])), wrong);
    assert_eq!(searched(&changed(Part::Lists, 3, &[0])), wrong);
    let outside = Err(Error::Corrupt(
        "a list names a passage the store does not hold",
    ));
    assert_eq!(searched(&changed(Part::Lists, 2, &[2])), outside);
}

#[test]
fn a_word_held_by_more_passages_than_the_store_has_is_refused_before_a_list_is_reserved() {
    let index = changed(Part::Words, 16, &u32::MAX.to_le_bytes());
    let wrong = Error::Corrupt("a word is held by more passages than the store has");
    assert_eq!(searched(&index), Err(wrong));
}

#[test]
fn a_page_that_announces_passages_it_does_not_have_is_refused_before_they_are_reserved() {
    let wrong = Error::Corrupt("a page's passages are not where its row says");
    for count in [0, 3, u32::MAX] {
        let index = changed(Part::Pages, 92, &count.to_le_bytes());
        assert_eq!(index.pages().err(), Some(wrong.clone()), "{count} passages");
    }
    let index = changed(Part::Pages, 88, &1_u32.to_le_bytes());
    assert_eq!(index.pages().err(), Some(wrong));
}

#[test]
fn a_short_number_reads_back_and_one_too_large_is_refused() {
    for n in [0, 1, 127, 128, 16_383, 16_384, u32::MAX - 1, u32::MAX] {
        let mut bytes = Vec::new();
        put(&mut bytes, n);
        let mut left = Short(&bytes);
        assert_eq!((left.next(), left.0.len()), (Ok(n), 0), "{n}");
    }
    let large = Err(Error::Corrupt("a number of a list is too large"));
    assert_eq!(Short(&[0xff, 0xff, 0xff, 0xff, 0x1f]).next(), large);
    assert_eq!(Short(&[0x80, 0x80, 0x80, 0x80, 0x80, 0]).next(), large);
    let early = Err(Error::Corrupt("a list ends before its content does"));
    assert_eq!(Short(&[0x80]).next(), early);
}

#[test]
fn counts_that_cannot_be_are_refused_where_a_score_would_divide_by_nothing() {
    // No word in all and none in the first passage, which a list says
    // holds one: two fields changed, as no single damaged byte does.
    let (mut bytes, index) = twice();
    bytes[40..48].fill(0);
    let lengths = index.head.start(Part::Lengths) as usize;
    bytes[lengths..lengths + 4].fill(0);
    let index = Indexed::memory(bytes, Limits::default()).unwrap();
    let wrong = Err(Error::Corrupt("a passage's counts cannot be"));
    assert_eq!(searched(&index), wrong);
    // A passage longer than all the words together.
    let (mut bytes, _) = twice();
    bytes[40..48].fill(0);
    let index = Indexed::memory(bytes, Limits::default()).unwrap();
    assert_eq!(searched(&index), wrong);
}

#[test]
fn a_list_longer_than_its_content_is_refused() {
    // "one" in both passages, "two" after it in the first: the lists of
    // "one" are six bytes, followed by those of "two".
    let pages = [page("a", "one two"), page("b", "one")];
    let live: Vec<&Page> = pages.iter().collect();
    let good = encode(&live, Accents::Fold).unwrap();
    let words = Indexed::memory(good.clone(), Limits::default()).unwrap();
    let row = words.head.start(Part::Words) as usize;
    assert_eq!(good[row + 20..row + 28], [4, 0, 0, 0, 2, 0, 0, 0]);
    let phrase = [vec!["one".to_string(), "two".to_string()]];
    let asked = |at: usize, len: u8, clauses: &[Vec<String>]| {
        let mut bytes = good.clone();
        bytes[row + at] = len;
        let index = Indexed::memory(bytes, Limits::default()).unwrap();
        index
            .search(clauses, false, 5, Each::Passage)
            .map(|h| h.len())
    };
    assert_eq!(asked(24, 2, &phrase), Ok(1));
    let long = Err(Error::Corrupt("a list does not end where its content does"));
    // Who holds the word, one byte too many; then where, one byte too many.
    assert_eq!(asked(20, 5, &[vec!["one".to_string()]]), long);
    assert_eq!(asked(24, 3, &phrase), long);
}
