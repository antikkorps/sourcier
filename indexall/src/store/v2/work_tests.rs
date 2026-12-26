//! The time rule against rows and lists that lie: what is refused for its
//! cost is refused from the dictionary alone, and no row makes a search
//! read more than the rule counted.

use super::Indexed;
use super::head::Part;
use super::row_tests::{changed, searched, twice};
use crate::store::Each;
use crate::{Error, Limits};

#[test]
fn a_search_over_the_work_allowed_is_refused_before_a_damaged_list_is_read() {
    let (mut bytes, index) = twice();
    let lists = index.head.start(Part::Lists) as usize;
    bytes[lists + 2] = 0;
    let with = |work: usize| {
        let limits = Limits {
            work,
            ..Limits::default()
        };
        searched(&Indexed::memory(bytes.clone(), limits).unwrap())
    };
    // The list is wrong, and who may read it is told so; who may not is
    // told that, from the dictionary alone.
    let wrong = Error::Corrupt("a list holds a passage twice or not at all");
    assert_eq!(with(2), Err(wrong));
    assert_eq!(with(1), Err(Error::TooMuchWork { limit: 1, work: 2 }));
}

#[test]
fn a_list_whose_size_is_not_that_of_what_it_holds_is_refused_at_the_dictionary() {
    let wrong = Err(Error::Corrupt(
        "a word's list is not the size of what it holds",
    ));
    // Two passages: four bytes at least, twenty at most.
    assert_eq!(
        searched(&changed(Part::Words, 20, &3_u32.to_le_bytes())),
        wrong
    );
    assert_eq!(
        searched(&changed(Part::Words, 20, &21_u32.to_le_bytes())),
        wrong
    );
    // One passage announced for a list of two: its size passes, its end does not.
    let long = Err(Error::Corrupt("a list does not end where its content does"));
    assert_eq!(
        searched(&changed(Part::Words, 16, &1_u32.to_le_bytes())),
        long
    );
}

#[test]
fn a_lookup_reads_no_more_of_a_word_than_it_compares() {
    // A row announcing letters to the end of their section and beyond what
    // the word asked can be: the lookup still answers, by its first bytes.
    let (_, index) = twice();
    let all = index.head.sizes[Part::Letters as usize] as u32;
    assert_eq!(all, 3);
    assert_eq!(
        searched(&changed(Part::Words, 4, &2_u32.to_le_bytes())),
        Ok(0)
    );
    let asked = |index: &Indexed, word: &str| {
        index
            .search(&[vec![word.to_string()]], false, 5, Each::Passage)
            .map(|h| h.len())
    };
    assert_eq!(asked(&index, "on"), Ok(0));
    assert_eq!(asked(&index, "ones"), Ok(0));
    assert_eq!(
        asked(&changed(Part::Words, 4, &2_u32.to_le_bytes()), "on"),
        Ok(2)
    );
}

#[test]
fn a_phrase_over_the_work_allowed_or_with_a_word_nowhere_reads_no_list() {
    // Both lists of "one" damaged: who holds it and where.
    let (mut bytes, index) = twice();
    let lists = index.head.start(Part::Lists) as usize;
    bytes[lists + 2] = 0;
    let with = |work: usize, phrase: [&str; 2]| {
        let limits = Limits {
            work,
            ..Limits::default()
        };
        let index = Indexed::memory(bytes.clone(), limits).unwrap();
        let clause = phrase.map(str::to_string).to_vec();
        index
            .search(&[clause], false, 5, Each::Passage)
            .map(|h| h.len())
    };
    // Two passages and two bytes of places, for each of the two words.
    assert_eq!(
        with(7, ["one", "one"]),
        Err(Error::TooMuchWork { limit: 7, work: 8 })
    );
    assert!(matches!(with(8, ["one", "one"]), Err(Error::Corrupt(_))));
    assert_eq!(with(1, ["one", "nowhere"]), Ok(0));
    assert_eq!(with(1, ["nowhere", "one"]), Ok(0));
}
