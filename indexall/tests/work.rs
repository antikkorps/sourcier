//! The time rule (docs/SPEC.md): what a search will read of the store's
//! lists is known before it reads them, and over the caller's limit the
//! search is refused, not left to run.

use indexall::{Error, Limits, Match, Scan, Settings, Writer};

mod common;
use common::{TestDir, dir, page};

/// Five pages of one passage, "the sun": each word is held by five
/// passages, once in each.
fn store() -> TestDir {
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    for i in 0..5 {
        w.replace(page(&format!("https://a.test/{i}"), &["the sun"]))
            .unwrap();
    }
    w.commit().unwrap();
    d
}

fn asked(d: &TestDir, work: usize, query: &str) -> Result<usize, Error> {
    let limits = Limits {
        work,
        ..Limits::default()
    };
    let scan = Scan::open(d, limits)?;
    scan.search(query, Match::Any, 10).map(|found| found.len())
}

#[test]
fn a_word_is_refused_one_under_the_passages_that_hold_it_and_answered_at_them() {
    let d = store();
    let over = Error::TooMuchWork { limit: 4, work: 5 };
    assert_eq!(asked(&d, 4, "the"), Err(over.clone()));
    assert_eq!(asked(&d, 5, "the"), Ok(5));
    let said = "the search's work would be 5, over the limit of 4";
    assert_eq!(over.to_string(), said);
    // Each word read is counted, and a word nowhere costs nothing.
    assert_eq!(
        asked(&d, 9, "the sun"),
        Err(Error::TooMuchWork { limit: 9, work: 10 })
    );
    assert_eq!(asked(&d, 10, "the sun"), Ok(5));
    assert_eq!(asked(&d, 5, "the moon"), Ok(5));
}

#[test]
fn a_phrase_costs_the_passages_of_its_words_and_the_bytes_of_their_places() {
    let d = store();
    // Two words, five passages each, one place of one byte in each.
    let over = Error::TooMuchWork {
        limit: 19,
        work: 20,
    };
    assert_eq!(asked(&d, 19, "\"the sun\""), Err(over));
    assert_eq!(asked(&d, 20, "\"the sun\""), Ok(5));
    // With a word beside it, read once more for itself.
    let both = Error::TooMuchWork {
        limit: 24,
        work: 25,
    };
    assert_eq!(asked(&d, 24, "\"the sun\" the"), Err(both));
    // A phrase one of whose words is nowhere reads no list.
    assert_eq!(asked(&d, 1, "\"the moon\""), Ok(0));
}

#[test]
fn the_querys_own_limits_and_the_hits_are_said_before_the_work() {
    let d = store();
    let limits = Limits {
        work: 1,
        query_words: 1,
        ..Limits::default()
    };
    let scan = Scan::open(&d, limits).unwrap();
    let words = Error::TooManyWords { limit: 1, words: 2 };
    assert_eq!(scan.search("the sun", Match::Any, 10).err(), Some(words));
    let hits = scan.search("the", Match::Any, 0).err();
    assert!(
        matches!(hits, Some(Error::HitsOutOfRange { .. })),
        "{hits:?}"
    );
    let work = Error::TooMuchWork { limit: 1, work: 5 };
    assert_eq!(scan.search("the", Match::Any, 10).err(), Some(work));
}

#[test]
fn a_limit_of_no_work_is_refused_when_a_store_opens() {
    let d = store();
    let limits = Limits {
        work: 0,
        ..Limits::default()
    };
    let wrong = Some(Error::InvalidLimit("work"));
    assert_eq!(Scan::open(&d, limits).err(), wrong);
    let settings = Settings {
        limits,
        ..Settings::default()
    };
    assert_eq!(Writer::open(&d, &settings).err(), wrong);
}

#[test]
fn by_default_every_query_of_single_words_passes_at_the_default_sizes() {
    let limits = Limits::default();
    assert_eq!(limits.work, 10_000_000);
    assert!(limits.query_words * limits.passages <= limits.work);
}

#[test]
fn a_word_asked_twice_is_read_once_and_a_phrase_reads_each_of_its_words() {
    let d = store();
    // The same clause twice is one clause; a phrase of one word is the word.
    assert_eq!(asked(&d, 5, "the the"), Ok(5));
    assert_eq!(asked(&d, 5, "\"the\" the"), Ok(5));
    // A word twice in a phrase is read twice.
    let twice = Error::TooMuchWork {
        limit: 19,
        work: 20,
    };
    assert_eq!(asked(&d, 19, "\"the the\""), Err(twice));
    assert_eq!(asked(&d, 20, "\"the the\""), Ok(0));
    assert_eq!(asked(&d, 1, "\"moon the\""), Ok(0));
}

#[test]
fn when_every_clause_is_asked_and_one_is_nowhere_no_list_is_read() {
    let d = store();
    let limits = Limits {
        work: 1,
        ..Limits::default()
    };
    let scan = Scan::open(&d, limits).unwrap();
    assert_eq!(
        scan.search("the moon", Match::All, 10).map(|f| f.len()),
        Ok(0)
    );
    // Any of them: the list of the word that is there is read, and counted.
    let over = Error::TooMuchWork { limit: 1, work: 5 };
    assert_eq!(
        scan.search("the moon", Match::Any, 10).err(),
        Some(over.clone())
    );
    assert_eq!(
        scan.search("the sun", Match::All, 10)
            .err()
            .map(|e| e.to_string()),
        Some("the search's work would be 10, over the limit of 1".into())
    );
    // One hit a text reads the same lists.
    let texts = scan.search_texts("the", Match::Any, 10, indexall::Each::Text);
    assert_eq!(texts.err(), Some(over));
}
