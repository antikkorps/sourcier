use indexall::{Accents, Error, Limits, Match, Query, Settings};

fn parse(text: &str) -> Result<Vec<Vec<String>>, Error> {
    Query::parse(text, Match::Any, &Settings::default()).map(|q| q.clauses().to_vec())
}
fn clause(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn words_are_clauses_and_a_quoted_run_is_one_phrase() {
    assert_eq!(
        parse("copper river"),
        Ok(vec![clause(&["copper"]), clause(&["river"])])
    );
    assert_eq!(
        parse("the \"Copper River\" delta"),
        Ok(vec![
            clause(&["the"]),
            clause(&["copper", "river"]),
            clause(&["delta"])
        ])
    );
    assert_eq!(parse("\"comet\""), Ok(vec![clause(&["comet"])]));
}

#[test]
fn a_whole_question_is_a_query_and_nothing_but_quotes_is_syntax() {
    let asked = parse("In what year was Varnelle founded? AND * why").unwrap();
    assert_eq!(
        asked.concat(),
        [
            "in", "what", "year", "was", "varnelle", "founded", "and", "why"
        ]
    );
}

#[test]
fn the_same_clause_written_twice_counts_once() {
    assert_eq!(
        parse("river River \"river\" \"river river\""),
        Ok(vec![clause(&["river"]), clause(&["river", "river"])])
    );
}

#[test]
fn the_query_is_read_by_the_stores_accent_rule() {
    let keep = Settings {
        accents: Accents::Keep,
        ..Settings::default()
    };
    assert_eq!(parse("ÉTÉ"), Ok(vec![clause(&["ete"])]));
    assert_eq!(
        Query::parse("ÉTÉ", Match::Any, &keep).unwrap().clauses(),
        [clause(&["été"])]
    );
}

#[test]
fn what_is_not_a_query_is_an_error() {
    assert_eq!(parse("copper \"river"), Err(Error::UnmatchedQuote));
    assert_eq!(parse("copper \" ... \""), Err(Error::EmptyPhrase));
    assert_eq!(parse(""), Err(Error::NoWords));
    assert_eq!(parse(" ?! "), Err(Error::NoWords));
}

#[test]
fn limits_are_checked_at_and_just_over_before_clauses_are_merged() {
    let limits = Limits {
        query_bytes: 11,
        query_words: 3,
        ..Limits::default()
    };
    let s = Settings {
        limits,
        ..Settings::default()
    };
    assert!(Query::parse("a b c ?????", Match::Any, &s).is_ok());
    assert_eq!(
        Query::parse("a b c ??????", Match::Any, &s),
        Err(Error::QueryTooLong {
            limit: 11,
            bytes: 12
        })
    );
    // Four words, though only one distinct clause.
    assert_eq!(
        Query::parse("a a a a", Match::Any, &s),
        Err(Error::TooManyWords { limit: 3, words: 4 })
    );
    assert!(Query::parse("\"a a\" a", Match::Any, &s).is_ok());
}

#[test]
fn the_limit_on_words_comes_before_the_syntax_and_counts_every_word_written() {
    let many = "x ".repeat(33);
    let over = Err(Error::TooManyWords {
        limit: 32,
        words: 33,
    });
    assert_eq!(parse(&format!("{many}\"")), over);
    assert_eq!(parse(&format!("{many}\"\"")), over);
    assert_eq!(parse(&format!("{many}\" ... \"")), over);
    // Too long comes first of all.
    let long = "x ".repeat(600);
    assert_eq!(
        parse(&format!("{long}\"")),
        Err(Error::QueryTooLong {
            limit: 1024,
            bytes: 1201
        })
    );
}
