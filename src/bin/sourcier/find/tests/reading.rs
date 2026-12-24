use super::*;

#[test]
fn pages_are_read_then_the_query_is_asked() {
    let (dir, mut s) = (store(), site());
    let ran = find(READ, &dir, Some(&mut s));
    assert_eq!((ran.code, ran.why.as_str()), (0, ""));
    assert_eq!(
        s.asked,
        ["/robots.txt", "/", "/varnelle", "/brask"],
        "seed first, then its links in document order"
    );
    assert_eq!(
        ran.err,
        "sourcier: read 3 pages in 3 attempts (0 failed, 0 repeated, 0 without text); no link left to follow.\n"
    );
    // Scores recomputed apart from the code: five passages of 5, 1, 1, 8 and
    // 7 words; `founded` is in two, `1432` in one.
    assert_eq!(
        ran.out,
        concat!(
            r#"{"schema":"sourcier-find-v2","type":"search","query":"founded 1432","match":"any","same_text":"one","pages":3,"passages":5,"hits":2}"#,
            "\n",
            r#"{"schema":"sourcier-find-v2","type":"hit","rank":1,"score":1694571732,"also":0,"url":"https://a.test/varnelle","title":"Varnelle","retrieved_at":7,"page_sha256":"32aea0ab7ace7b649b958fca6501cf370c2d430fc66aa988359d3acc5d7b58bd","start":0,"end":42,"preformatted":false,"text":"Varnelle was founded in 1432 on the river."}"#,
            "\n",
            r#"{"schema":"sourcier-find-v2","type":"hit","rank":2,"score":705036387,"also":0,"url":"https://a.test/brask","title":"Brask","retrieved_at":7,"page_sha256":"edd8c2ebbf41db12acce7d67782e7c3ae0ef6c06f9af103fd32528d3381f8565","start":0,"end":35,"preformatted":false,"text":"Brask is a village founded in 1701."}"#,
            "\n",
        )
    );

    // Asked again with nothing to read: the same lines, and no request.
    let again = find("find|founded 1432", &dir, None);
    assert_eq!(
        (again.out, again.err.as_str(), again.code),
        (ran.out, "", 0)
    );
}

#[test]
fn match_all_and_hits_bound_what_is_returned() {
    let (dir, mut s) = (store(), site());
    find(READ, &dir, Some(&mut s));
    let all = find("find|founded 1432|--match|all", &dir, None);
    assert!(
        all.out
            .contains(r#""match":"all","same_text":"one","pages":3,"passages":5,"hits":1}"#)
    );
    assert_eq!(all.out.lines().count(), 2);
    let one = find("find|founded|--hits|1", &dir, None);
    assert!(one.out.contains(r#""hits":1}"#));
    assert_eq!(one.out.lines().count(), 2);
    let none = find("find|comet", &dir, None);
    assert_eq!((none.out.lines().count(), none.code), (1, 0));
    assert!(none.out.contains(r#""hits":0}"#));
}

#[test]
fn a_page_that_fails_does_not_stop_the_others() {
    let (dir, mut s) = (store(), site());
    s.pages.remove("/varnelle");
    let ran = find(READ, &dir, Some(&mut s));
    assert_eq!(
        ran.err,
        "sourcier: a page was not read: the request returned HTTP status 404.\n\
         sourcier: read 2 pages in 3 attempts (1 failed, 0 repeated, 0 without text); no link left to follow.\n"
    );
    assert!(
        ran.out.contains(r#""pages":2,"passages":4,"hits":1}"#),
        "{}",
        ran.out
    );
    assert!(ran.out.contains(r#""url":"https://a.test/brask""#));
}

#[test]
fn no_page_read_fails_with_the_first_page_s_code_and_keeps_the_store() {
    let dir = store();
    find(READ, &dir, Some(&mut site()));
    let before = std::fs::read(dir.join("passages.bin")).unwrap();
    let mut empty = Site::default();
    let missing = find(READ, &dir, Some(&mut empty));
    assert_eq!(
        (missing.code, missing.why.as_str(), missing.out.as_str()),
        (3, "the request returned HTTP status 404", "")
    );
    let mut down = site();
    down.down = Some(NetError::Tls);
    let cut = find(READ, &dir, Some(&mut down));
    assert_eq!((cut.code, cut.out.as_str()), (4, ""));
    assert_eq!(std::fs::read(dir.join("passages.bin")).unwrap(), before);

    // A starting URL the rules of fetching refuse is a refusal; one that is
    // no URL is a mistake of the caller. Neither costs a site a request.
    let mut untouched = site();
    for (from, code, why) in [
        (
            "http://a.test/",
            3,
            "--from uses a scheme or a port that is not allowed",
        ),
        (
            "ftp://a.test/",
            3,
            "--from uses a scheme or a port that is not allowed",
        ),
        (
            "https://a.test:8443/",
            3,
            "--from uses a scheme or a port that is not allowed",
        ),
        (
            "https://me@a.test/",
            3,
            "--from contains a username or password",
        ),
        (
            "https://:secret@a.test/",
            3,
            "--from contains a username or password",
        ),
        ("https://", 2, "--from is not a URL that may be read"),
        ("a.test", 2, "--from is not a URL that may be read"),
    ] {
        let words = format!("find|founded|--from|{from}");
        let refused = find(&words, &dir, Some(&mut untouched));
        assert_eq!((refused.code, refused.why.as_str()), (code, why), "{from}");
    }
    assert!(untouched.asked.is_empty());
}

#[test]
fn the_page_limit_stops_the_reading() {
    let (dir, mut s) = (store(), site());
    let ran = find(&format!("{READ}|--pages|2"), &dir, Some(&mut s));
    assert_eq!(
        ran.err,
        "sourcier: read 2 pages in 2 attempts (0 failed, 0 repeated, 0 without text); the page limit was reached.\n"
    );
    assert_eq!(s.asked, ["/robots.txt", "/", "/varnelle"]);
    assert!(ran.out.contains(r#""pages":2,"#));
}

#[test]
fn a_budget_spent_before_any_page_is_a_failure_of_the_network() {
    let (dir, mut s) = (store(), site());
    s.slow = Duration::from_secs(5);
    let ran = find(&format!("{READ}|--budget-seconds|3"), &dir, Some(&mut s));
    assert_eq!(
        (ran.code, ran.why.as_str(), ran.out.as_str()),
        (4, "the time budget ran out before a page was read", "")
    );
    assert_eq!(s.asked, ["/robots.txt"]);
    assert_eq!(
        find("find|founded", &dir, None).code,
        1,
        "nothing was committed"
    );
}
