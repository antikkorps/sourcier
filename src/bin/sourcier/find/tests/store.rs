use super::*;

#[test]
fn a_site_that_says_search_no_is_not_kept_and_goes_out() {
    let (dir, mut s) = (store(), site());
    s.robots = "Content-Signal: search=no";
    let refused = find(READ, &dir, Some(&mut s));
    assert!(
        refused.out.contains(r#""pages":0,"passages":0,"hits":0}"#),
        "{}",
        refused.out
    );
    assert!(refused.err.starts_with("sourcier: read 3 pages"));

    let kept = find(READ, &dir, Some(&mut site()));
    assert!(kept.out.contains(r#""pages":3,"#));
    let mut later = site();
    later.robots = "Content-Signal: search=no";
    let gone = find(READ, &dir, Some(&mut later));
    assert!(
        gone.out.contains(r#""pages":0,"passages":0,"hits":0}"#),
        "{}",
        gone.out
    );
}

#[test]
fn a_page_read_again_replaces_what_was_kept() {
    let (dir, mut s) = (store(), site());
    find(READ, &dir, Some(&mut s));
    let mut changed = site();
    changed
        .pages
        .insert("/varnelle", "<p>Varnelle was founded in 1500.</p>".into());
    let ran = find(
        "find|1432 1500|--from|https://a.test/|--time|9",
        &dir,
        Some(&mut changed),
    );
    assert!(
        ran.out.contains(r#""pages":3,"passages":5,"hits":1}"#),
        "{}",
        ran.out
    );
    assert!(ran.out.contains(r#""title":"","retrieved_at":9,"#));
    assert!(
        ran.out
            .contains(r#""text":"Varnelle was founded in 1500.""#)
    );
}

#[test]
fn a_store_that_cannot_serve_says_why_before_any_request() {
    let (dir, mut s) = (store(), site());
    let holder = Writer::open(&dir, &Settings::default()).unwrap();
    let busy = find(READ, &dir, Some(&mut s));
    assert_eq!(
        (busy.code, busy.why.as_str()),
        (1, "another writer holds the store")
    );
    drop(holder);
    let never = find("find|founded", &dir, None);
    assert_eq!(
        (never.code, never.why.as_str()),
        (1, "nothing was ever committed to this store")
    );
    let wordless = find("find|?!|--from|https://a.test/", &dir, Some(&mut s));
    assert_eq!(
        (wordless.code, wordless.why.as_str()),
        (2, "the query holds no word")
    );
    assert!(s.asked.is_empty());
}

#[test]
fn a_passage_limit_under_what_the_store_holds_is_a_refusal() {
    let (dir, mut s) = (store(), site());
    find(READ, &dir, Some(&mut s));
    s.asked.clear();
    let ran = find(&format!("{READ}|--passage-bytes|10"), &dir, Some(&mut s));
    assert_eq!(ran.code, 3);
    assert!(ran.why.contains("over the limit of 10"), "{}", ran.why);
    assert!(s.asked.is_empty());
    let short = find("find|founded|--url-bytes|10", &dir, None);
    assert_eq!(short.code, 3);
    assert!(short.why.contains("the URL is"), "{}", short.why);
    assert_eq!(
        Scan::open(&dir, indexall::Limits::default())
            .unwrap()
            .pages()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn a_store_written_under_the_other_accent_rule_is_refused_when_only_asked() {
    let dir = store();
    let keep = Settings {
        accents: indexall::Accents::Keep,
        ..Settings::default()
    };
    let mut writer = Writer::open(&dir, &keep).unwrap();
    let passage = indexall::Passage {
        text: "café".into(),
        start: 0,
        end: 5,
        preformatted: false,
    };
    let page = indexall::Page {
        url: "https://a.test/".into(),
        title: String::new(),
        retrieved_at: 0,
        page_sha256: "0".repeat(64),
        passages: vec![passage],
    };
    writer.replace(page).unwrap();
    writer.commit().unwrap();
    drop(writer);
    let mut s = site();
    for ran in [
        find("find|cafe", &dir, None),
        find(READ, &dir, Some(&mut s)),
    ] {
        assert_eq!(
            (ran.code, ran.why.as_str(), ran.out.as_str()),
            (1, "the store was created with the other accent setting", "")
        );
    }
    assert!(s.asked.is_empty());
}

#[test]
fn a_search_over_the_work_allowed_is_a_refusal_not_a_wrong_command() {
    let over = indexall::Error::TooMuchWork { limit: 1, work: 2 };
    let failure = super::super::searched(over);
    let said = "the search's work would be 2, over the limit of 1";
    assert_eq!((failure.0, failure.1.as_str()), (3, said));
}
