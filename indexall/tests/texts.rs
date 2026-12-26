use indexall::{Counted, Each, Limits, Match, Page, Scan, Settings, Writer};

mod common;
use common::{dir, page};

/// A section that is also on its chapter's page, and a line a page repeats.
fn scan() -> Scan {
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    for p in [
        page(
            "https://a.test/part",
            &["sun lake", "comet sun road", "leaf"],
        ),
        page("https://a.test/chapter", &["comet sun road", "comet comet"]),
        page(
            "https://a.test/notice",
            &["comet sun road", "sea", "comet sun road"],
        ),
    ] {
        w.replace(p).unwrap();
    }
    w.commit().unwrap();
    Scan::open(&d, Limits::default()).unwrap()
}

fn line(c: &Counted) -> (&str, &str, u64, usize) {
    let (page, passage) = (&c.found.page, &c.found.passage);
    (
        page.url.as_str(),
        passage.text.as_str(),
        passage.start,
        c.also,
    )
}

fn shown(scan: &Scan, each: Each, hits: usize) -> Vec<(&'static str, &'static str, u64, usize)> {
    // The hits own their texts; a test keeps them for as long as it runs.
    let found = scan.search_texts("comet", Match::Any, hits, each).unwrap();
    found.leak().iter().map(line).collect()
}

#[test]
fn a_text_is_given_once_at_its_first_place_with_the_count_of_the_others() {
    let scan = scan();
    assert_eq!(
        shown(&scan, Each::Text, 10),
        [
            ("https://a.test/chapter", "comet comet", 15, 0),
            ("https://a.test/part", "comet sun road", 9, 3),
        ]
    );
}

#[test]
fn every_passage_is_given_when_asked_and_search_is_that() {
    let scan = scan();
    let every = shown(&scan, Each::Passage, 10);
    let places: Vec<_> = every.iter().map(|e| (e.0, e.2, e.3)).collect();
    assert_eq!(
        places,
        [
            ("https://a.test/chapter", 15, 0),
            ("https://a.test/part", 9, 3),
            ("https://a.test/chapter", 0, 3),
            ("https://a.test/notice", 0, 3),
            ("https://a.test/notice", 19, 3),
        ]
    );
    let counted = scan.search_texts("comet", Match::Any, 10, Each::Passage);
    let found: Vec<_> = counted.unwrap().into_iter().map(|c| c.found).collect();
    assert_eq!(scan.search("comet", Match::Any, 10).unwrap(), found);
}

#[test]
fn the_score_of_a_text_is_the_score_of_its_passage() {
    let scan = scan();
    let score = |each| {
        let found = scan
            .search_texts("comet sun", Match::Any, 10, each)
            .unwrap();
        let of = |c: &Counted| (c.found.passage.text.clone(), c.found.score);
        found.iter().map(of).collect::<Vec<_>>()
    };
    let (texts, mut passages) = (score(Each::Text), score(Each::Passage));
    passages.dedup();
    assert_eq!(texts, passages);
}

#[test]
fn the_hits_asked_are_distinct_texts_not_passages() {
    let scan = scan();
    assert_eq!(shown(&scan, Each::Text, 2).len(), 2);
    let one = scan
        .search_texts("road", Match::Any, 1, Each::Text)
        .unwrap();
    assert_eq!((one.len(), one[0].also), (1, 3));
    // Two passages of the same text fill two places when each is asked.
    let two = shown(&scan, Each::Passage, 2);
    assert_eq!(two[1].1, "comet sun road");
    let other = scan.search_texts("sun", Match::Any, 2, Each::Text).unwrap();
    let texts: Vec<_> = other
        .iter()
        .map(|c| c.found.passage.text.as_str())
        .collect();
    assert_eq!(texts.len(), 2);
    assert_ne!(texts[0], texts[1]);
}

#[test]
fn only_the_same_bytes_are_the_same_text() {
    // Same words, same score, other bytes: a capital, a space, a full stop.
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    let texts = [
        "comet road",
        "Comet road",
        "comet  road",
        "comet road.",
        "comet road",
    ];
    w.replace(page("https://a.test/", &texts)).unwrap();
    w.commit().unwrap();
    let scan = Scan::open(&d, Limits::default()).unwrap();
    let found = scan.search_texts("comet", Match::Any, 10, Each::Text);
    let also: Vec<_> = found.unwrap().iter().map(|c| c.also).collect();
    assert_eq!(also, [1, 0, 0, 0]);
}

#[test]
fn a_text_that_does_not_hold_every_word_is_left_out_with_all_its_places() {
    let scan = scan();
    let all = |each| {
        scan.search_texts("comet road", Match::All, 10, each)
            .unwrap()
    };
    let found = all(Each::Text);
    let texts: Vec<_> = found.iter().map(line).collect();
    assert_eq!(texts, [("https://a.test/part", "comet sun road", 9, 3)]);
    assert_eq!(all(Each::Passage).len(), 4);
}

#[test]
fn a_repeated_text_still_weighs_as_often_as_it_is_held() {
    // `road` is in four passages of eight, whatever is shown: the score a
    // reviewer computed apart from the code. Counted in one text of five,
    // it would be 1089231284.
    let scan = scan();
    for each in [Each::Text, Each::Passage] {
        let found = scan.search_texts("road", Match::Any, 1, each).unwrap();
        assert_eq!(found[0].found.score, 609_969_519);
    }
}

#[test]
fn a_repeated_text_without_every_word_goes_with_all_its_places() {
    let scan = scan();
    for each in [Each::Text, Each::Passage] {
        let found = scan.search_texts("sun lake", Match::All, 10, each).unwrap();
        let texts: Vec<_> = found.iter().map(line).collect();
        assert_eq!(texts, [("https://a.test/part", "sun lake", 0, 0)]);
    }
}

#[test]
fn the_place_shown_keeps_its_own_kind_of_passage() {
    let mut code: Page = page("https://a.test/", &["comet", "comet"]);
    code.passages[0].preformatted = true;
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(code).unwrap();
    w.commit().unwrap();
    let scan = Scan::open(&d, Limits::default()).unwrap();
    let kinds = |each| {
        let found = scan.search_texts("comet", Match::Any, 10, each).unwrap();
        let kind = |c: &Counted| (c.found.passage.preformatted, c.also);
        found.iter().map(kind).collect::<Vec<_>>()
    };
    assert_eq!(kinds(Each::Text), [(true, 1)]);
    assert_eq!(kinds(Each::Passage), [(true, 1), (false, 1)]);
}

#[test]
fn a_writer_names_the_pages_it_holds_in_reading_order() {
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    for url in ["https://b.test/", "file:a.txt", "https://a.test/"] {
        w.replace(page(url, &["comet"])).unwrap();
    }
    w.remove("https://b.test/").unwrap();
    w.replace(page("file:a.txt", &["sun"])).unwrap();
    assert_eq!(
        w.urls().collect::<Vec<_>>(),
        ["https://a.test/", "file:a.txt"]
    );
}
