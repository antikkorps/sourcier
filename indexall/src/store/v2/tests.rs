//! Format 2 against the reading of every passage: the same hits, the
//! same scores to the billionth, the same order, on stores drawn at random.

use super::verify::verify;
use super::{Indexed, encode};
use crate::store::test_support::{Rng, dir};
use crate::store::whole::Whole;
use crate::store::{Counted, Each, Page, Passage};
use crate::{Accents, Limits, Match, Query, Settings};

fn word(rng: &mut Rng) -> String {
    // A few words are everywhere, most are rare, as in a text.
    let n = match rng.below(100) < 40 {
        true => rng.below(4),
        false => 4 + rng.below(60),
    };
    match n {
        7 => ["été", "Éte", "naïve", "où"][rng.below(4) as usize].to_string(),
        n => format!("w{n}"),
    }
}

fn text(rng: &mut Rng) -> String {
    let words: Vec<String> = (0..1 + rng.below(9)).map(|_| word(rng)).collect();
    words.join(" ")
}

pub(super) fn drawn(rng: &mut Rng) -> Vec<Page> {
    let mut pages = Vec::new();
    for p in 0..2 + rng.below(12) {
        let (mut passages, mut at) = (Vec::new(), 0);
        for _ in 0..1 + rng.below(8) {
            let text = text(rng);
            let (start, end) = (at, at + text.len() as u64);
            at = end + rng.below(3);
            let preformatted = rng.below(4) == 0;
            passages.push(Passage {
                text,
                start,
                end,
                preformatted,
            });
        }
        pages.push(Page {
            url: format!("https://site.example/{p}"),
            title: text(rng),
            retrieved_at: rng.next() as i64,
            page_sha256: "0123456789abcdef".repeat(4),
            passages,
        });
    }
    pages
}

fn by_whole(whole: &Whole, query: &str, mode: Match, hits: usize, each: Each) -> Vec<Counted> {
    let query = Query::parse(query, mode, &Settings::default()).unwrap();
    let found = whole.search(query.clauses(), mode == Match::All, hits, each);
    whole.counted(&found.unwrap())
}

fn by_index(index: &Indexed, query: &str, mode: Match, hits: usize, each: Each) -> Vec<Counted> {
    let query = Query::parse(query, mode, &Settings::default()).unwrap();
    let found = index.search(query.clauses(), mode == Match::All, hits, each);
    index.counted(&found.unwrap()).unwrap()
}

fn asked(rng: &mut Rng) -> (String, Match, usize, Each) {
    let query = match rng.below(3) {
        0 => format!("\"{}\" {}", text(rng), word(rng)),
        _ => text(rng),
    };
    let mode = [Match::Any, Match::All][rng.below(2) as usize];
    let each = [Each::Text, Each::Passage][rng.below(2) as usize];
    (query, mode, 1 + rng.below(12) as usize, each)
}

#[test]
fn the_lists_give_what_the_scan_gives_on_stores_drawn_at_random() {
    let (mut found, mut phrases) = (0, 0);
    for seed in 0..300 {
        let mut rng = Rng::new(seed);
        let pages = drawn(&mut rng);
        let whole = Whole::new(pages.clone(), Accents::Fold).unwrap();
        let live: Vec<&Page> = pages.iter().collect();
        let bytes = encode(&live, Accents::Fold).unwrap();
        let index = Indexed::memory(bytes, Limits::default()).unwrap();
        for _ in 0..12 {
            let (query, mode, hits, each) = asked(&mut rng);
            let want = by_whole(&whole, &query, mode, hits, each);
            let got = by_index(&index, &query, mode, hits, each);
            assert_eq!(got, want, "seed {seed}: {query:?} {mode:?} {each:?}");
            found += usize::from(!want.is_empty());
            phrases += usize::from(!want.is_empty() && query.starts_with('"'));
        }
    }
    assert!(found > 1500, "{found} queries found something");
    assert!(
        phrases > 100,
        "{phrases} queries with a phrase found something"
    );
}

#[test]
fn a_file_read_piece_by_piece_answers_as_one_read_whole() {
    let (d, mut rng) = (dir(), Rng::new(7));
    let pages = drawn(&mut rng);
    let bytes = encode(&pages.iter().collect::<Vec<_>>(), Accents::Fold).unwrap();
    let path = d.join("two.bin");
    std::fs::write(&path, &bytes).unwrap();
    let file = Indexed::open(std::fs::File::open(&path).unwrap(), Limits::default()).unwrap();
    let whole = Indexed::memory(bytes, Limits::default()).unwrap();
    for _ in 0..40 {
        let (query, mode, hits, each) = asked(&mut rng);
        let want = by_index(&whole, &query, mode, hits, each);
        assert_eq!(by_index(&file, &query, mode, hits, each), want);
    }
    assert_eq!(file.pages().unwrap(), pages);
}

#[test]
fn the_pages_come_back_as_they_were_given_and_the_file_verifies() {
    for seed in 0..50 {
        let pages = drawn(&mut Rng::new(seed));
        for accents in [Accents::Fold, Accents::Keep] {
            let bytes = encode(&pages.iter().collect::<Vec<_>>(), accents).unwrap();
            let (back, rule) = verify(bytes, &Limits::default()).unwrap();
            assert_eq!((back, rule), (pages.clone(), accents));
        }
    }
}

#[test]
fn the_same_pages_give_the_same_file_and_an_empty_store_is_one() {
    let pages = drawn(&mut Rng::new(3));
    let live: Vec<&Page> = pages.iter().collect();
    assert_eq!(encode(&live, Accents::Fold), encode(&live, Accents::Fold));
    let empty = encode(&[], Accents::Keep).unwrap();
    assert_eq!(
        verify(empty, &Limits::default()),
        Ok((Vec::new(), Accents::Keep))
    );
}
