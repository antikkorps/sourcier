use indexall::{Error, Hit, Limits, Match, Query, Settings, rank};

const FOUR: [&str; 4] = [
    "comet comet sun",
    "cloud lake sun",
    "leaf road sun",
    "sea lake road",
];

fn ask(passages: &[&str], text: &str, mode: Match, hits: usize) -> Result<Vec<Hit>, Error> {
    let s = Settings::default();
    rank(passages, &Query::parse(text, mode, &s)?, hits, &s)
}
fn any(passages: &[&str], text: &str) -> Vec<(usize, u64)> {
    ask(passages, text, Match::Any, 100)
        .unwrap()
        .iter()
        .map(|h| (h.passage, h.score))
        .collect()
}

#[test]
fn the_hand_case_of_the_spec() {
    assert_eq!(any(&FOUR, "comet"), [(0, 1_655_462_606)]);
    assert_eq!(any(&FOUR, "lake"), [(1, 693_147_181), (3, 693_147_181)]);
}

#[test]
fn ties_go_to_the_passage_read_first_before_the_best_are_kept() {
    let hits = ask(&FOUR, "lake", Match::Any, 1).unwrap();
    assert_eq!(
        hits,
        [Hit {
            passage: 1,
            score: 693_147_181
        }]
    );
    // Three equal matches and room for two: the last one read is the one dropped.
    let same = ["sun a", "x y", "sun b", "sun c"];
    assert_eq!(
        ask(&same, "sun", Match::Any, 2)
            .unwrap()
            .iter()
            .map(|h| h.passage)
            .collect::<Vec<_>>(),
        [0, 2]
    );
}

#[test]
fn any_keeps_a_passage_holding_one_clause_and_all_asks_for_each() {
    assert_eq!(
        any(&FOUR, "comet road")
            .iter()
            .map(|h| h.0)
            .collect::<Vec<_>>(),
        [0, 2, 3]
    );
    let all = ask(&FOUR, "lake road", Match::All, 100).unwrap();
    assert_eq!(all.iter().map(|h| h.passage).collect::<Vec<_>>(), [3]);
    // The score is the sum of the parts of the clauses held.
    let (lake, road) = (any(&FOUR, "lake")[1].1, any(&FOUR, "road")[1].1);
    assert_eq!(all[0].score, lake + road);
}

#[test]
fn a_rare_word_outweighs_common_ones_in_a_whole_question() {
    let passages = [
        "the city of the north was old",
        "the city varnelle was founded in 1432",
        "the year was the year of the fire",
    ];
    let hits = any(&passages, "In what year was the city Varnelle founded?");
    assert_eq!(hits[0].0, 1);
    assert!(hits.iter().all(|h| h.1 > 0) && hits.len() == 3);
}

#[test]
fn a_phrase_is_its_words_next_to_each_other_and_overlaps_count() {
    let passages = [
        "copper river",
        "river copper",
        "copper the river",
        "la la la",
    ];
    assert_eq!(
        any(&passages, "\"copper river\"")
            .iter()
            .map(|h| h.0)
            .collect::<Vec<_>>(),
        [0]
    );
    // "la la" occurs twice in "la la la": more than once, so it outscores a single one.
    let twice = any(&["la la la x y z", "la la b c d e"], "\"la la\"");
    assert!(twice[0].0 == 0 && twice[0].1 > twice[1].1);
}

#[test]
fn a_word_never_runs_across_two_passages_and_a_longer_passage_scores_less() {
    assert_eq!(any(&["copper", "river"], "\"copper river\""), []);
    let hits = any(&["sun", "sun and many other words here", "moon"], "sun");
    assert!(hits[0].0 == 0 && hits[0].1 > hits[1].1);
}

#[test]
fn a_word_every_passage_holds_still_counts_and_nothing_matches_nothing() {
    let hits = any(&["sun a", "sun b"], "sun");
    assert!(hits.len() == 2 && hits[0].1 > 0);
    assert_eq!(any(&FOUR, "unwrittenword"), []);
    assert_eq!(any(&[], "sun"), []);
    assert_eq!(any(&["", "?!"], "sun"), []);
}

#[test]
fn limits_name_what_was_passed() {
    let limits = Limits {
        hits: 2,
        passage_bytes: 5,
        passages: 2,
        ..Limits::default()
    };
    let s = Settings {
        limits,
        ..Settings::default()
    };
    let q = Query::parse("sun", Match::Any, &s).unwrap();
    assert_eq!(
        rank(&["sun"], &q, 0, &s),
        Err(Error::HitsOutOfRange { limit: 2, asked: 0 })
    );
    assert_eq!(
        rank(&["sun"], &q, 3, &s),
        Err(Error::HitsOutOfRange { limit: 2, asked: 3 })
    );
    assert!(rank(&["sunny", "sun"], &q, 2, &s).is_ok());
    assert_eq!(
        rank(&["sun", "sunnyy"], &q, 1, &s),
        Err(Error::PassageTooLong {
            limit: 5,
            bytes: 6,
            passage: 1
        })
    );
    assert_eq!(
        rank(&["a", "b", "c"], &q, 1, &s),
        Err(Error::TooManyPassages {
            limit: 2,
            passages: 3
        })
    );
}

#[test]
fn the_best_kept_are_the_first_of_the_whole_order() {
    // Scores differ by length; the top three of a hundred must be those of a full sort.
    let texts: Vec<String> = (0..100)
        .map(|i| format!("sun {}", "pad ".repeat((i * 37) % 23)))
        .collect();
    let passages: Vec<&str> = texts.iter().map(String::as_str).collect();
    let all = ask(&passages, "sun", Match::Any, 100).unwrap();
    let mut sorted = all.clone();
    sorted.sort_by(|a, b| b.score.cmp(&a.score).then(a.passage.cmp(&b.passage)));
    assert_eq!(all, sorted);
    assert_eq!(ask(&passages, "sun", Match::Any, 3).unwrap(), sorted[..3]);
}

#[test]
fn passages_are_read_by_the_same_accent_rule_as_the_query() {
    use indexall::Accents;
    let passages = ["ÉTÉ en ville", "ete en mer", "hiver"];
    assert_eq!(
        any(&passages, "été")
            .iter()
            .map(|h| h.0)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    let keep = Settings {
        accents: Accents::Keep,
        ..Settings::default()
    };
    let exact = rank(
        &passages,
        &Query::parse("été", Match::Any, &keep).unwrap(),
        10,
        &keep,
    )
    .unwrap();
    assert_eq!(exact.iter().map(|h| h.passage).collect::<Vec<_>>(), [0]);
}

#[test]
fn a_query_is_ranked_by_the_rules_it_was_read_with_or_refused() {
    use indexall::Accents;
    let (fold, keep) = (
        Settings::default(),
        Settings {
            accents: Accents::Keep,
            ..Settings::default()
        },
    );
    let passages = ["été", "ete"];
    for (read, ranked) in [(&fold, &keep), (&keep, &fold)] {
        let q = Query::parse("été", Match::Any, read).unwrap();
        assert_eq!(rank(&passages, &q, 5, ranked), Err(Error::RulesDiffer));
    }
    // Read under wide limits, ranked under narrow ones: the query's own size is checked again.
    let q = Query::parse("a a b", Match::Any, &fold).unwrap();
    let narrow = |limits: Limits| Settings {
        limits,
        ..Settings::default()
    };
    assert_eq!(
        rank(
            &passages,
            &q,
            5,
            &narrow(Limits {
                query_bytes: 4,
                ..Limits::default()
            })
        ),
        Err(Error::QueryTooLong { limit: 4, bytes: 5 })
    );
    assert_eq!(
        rank(
            &passages,
            &q,
            5,
            &narrow(Limits {
                query_words: 2,
                ..Limits::default()
            })
        ),
        Err(Error::TooManyWords { limit: 2, words: 3 })
    );
}

#[test]
fn a_passage_with_no_word_counts_among_the_passages_and_adds_no_length() {
    // N = 2, n = 1, f = 1, L = 1, T = 1: ln(6/3) × 44 / (20 + 6 + 36), by hand.
    assert_eq!(any(&["sun", "?!"], "sun"), [(0, 491_910_903)]);
}

#[test]
fn a_clause_found_counts_for_one_billionth_at_least() {
    // A word every passage holds, in a passage so long that its part rounds to nothing.
    let long = format!("x {}", "y ".repeat(50_000));
    let mut passages = vec!["x"; 99_999];
    passages.push(&long);
    let limits = Limits {
        passage_bytes: 110_000,
        hits: 100_000,
        ..Limits::default()
    };
    let s = Settings {
        limits,
        ..Settings::default()
    };
    let hits = rank(
        &passages,
        &Query::parse("x", Match::Any, &s).unwrap(),
        100_000,
        &s,
    )
    .unwrap();
    assert_eq!(hits.len(), 100_000);
    assert_eq!(
        *hits.last().unwrap(),
        Hit {
            passage: 99_999,
            score: 1
        }
    );
}

#[test]
fn words_and_phrases_of_one_query_are_each_counted_under_their_own_clause() {
    // A phrase written before the words, and words not in alphabetical order.
    let passages = ["sun x", "la la y", "zebra z", "apple w w w"];
    let found = any(&passages, "\"la la\" zebra sun apple");
    // Each passage holds one clause, so it scores what that clause alone gives it.
    let alone = |text: &str| any(&passages, text)[0];
    let mut expected = [
        alone("sun"),
        alone("\"la la\""),
        alone("zebra"),
        alone("apple"),
    ];
    expected.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    assert_eq!(found, expected);
    assert_eq!(
        expected.iter().map(|h| h.0).collect::<Vec<_>>(),
        [0, 2, 1, 3]
    );
    let all = ask(
        &["zebra sun", "zebra apple la la", "la la sun apple zebra"],
        "\"la la\" zebra sun apple",
        Match::All,
        5,
    )
    .unwrap();
    assert_eq!(all.iter().map(|h| h.passage).collect::<Vec<_>>(), [2]);
}

#[test]
fn a_query_over_a_limit_is_the_limit_s_error_before_any_other() {
    // docs/SPEC.md, "A query": its limits are "checked before anything
    // else". Read under wide limits and another accent rule, then ranked
    // under narrow ones: the limit speaks first, not the rule.
    let wide = Settings {
        accents: indexall::Accents::Keep,
        ..Settings::default()
    };
    let query = Query::parse("comet sun lake", Match::Any, &wide).unwrap();
    let mut narrow = Settings::default();
    narrow.limits.query_words = 2;
    assert_eq!(
        rank(&FOUR, &query, 1, &narrow),
        Err(Error::TooManyWords { limit: 2, words: 3 })
    );
    narrow.limits.query_words = 32;
    narrow.limits.query_bytes = 5;
    assert_eq!(
        rank(&FOUR, &query, 0, &narrow),
        Err(Error::QueryTooLong {
            limit: 5,
            bytes: 14
        })
    );
    // Within the limits, the other rule is still refused.
    assert_eq!(
        rank(&FOUR, &query, 1, &Settings::default()),
        Err(Error::RulesDiffer)
    );
}
