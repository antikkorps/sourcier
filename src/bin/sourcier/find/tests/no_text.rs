use super::*;

const EMPTY: &str = include_str!("../../../../../tests/cli/no-text.html");

#[test]
fn find_reports_one_page_without_passages_and_keeps_the_two_pages_with_text() {
    for body in [
        EMPTY,
        include_str!("../../../../../tests/pages/only-space.html"),
    ] {
        let (dir, mut s) = (store(), site());
        s.pages.insert("/varnelle", body.into());
        let ran = find(READ, &dir, Some(&mut s));
        assert_eq!((ran.code, ran.why.as_str()), (0, ""));
        let stored = Scan::open(&dir, Settings::default().limits).unwrap();
        let pages = stored.pages().unwrap();
        let urls: Vec<_> = pages.iter().map(|p| p.url.as_str()).collect();
        assert_eq!(urls, ["https://a.test/", "https://a.test/brask"]);
        assert_eq!(
            ran.err,
            "sourcier: a page holds no text.\n\
             sourcier: read 3 pages in 3 attempts (0 failed, 0 repeated, 1 without text); no link left to follow.\n"
        );
    }
}

#[test]
fn find_commits_a_reading_with_only_an_empty_page() {
    let (dir, mut s) = (store(), site());
    s.pages.insert("/", EMPTY.into());
    let ran = find(READ, &dir, Some(&mut s));
    assert_eq!((ran.code, ran.why.as_str()), (0, ""));
    assert!(dir.join("passages.bin").is_file());
    assert!(ran.out.contains(r#""pages":0,"passages":0,"hits":0}"#));
    assert_eq!(
        ran.err,
        "sourcier: a page holds no text.\n\
         sourcier: read 1 pages in 1 attempts (0 failed, 0 repeated, 1 without text); no link left to follow.\n"
    );
}

#[test]
fn a_page_that_lost_its_text_leaves_the_store() {
    let (dir, mut s) = (store(), site());
    assert_eq!(find(READ, &dir, Some(&mut s)).code, 0);
    let stored = Scan::open(&dir, Settings::default().limits).unwrap();
    assert!(
        stored
            .pages()
            .unwrap()
            .iter()
            .any(|p| p.url == "https://a.test/varnelle")
    );
    s.pages.insert("/varnelle", EMPTY.into());
    let ran = find(READ, &dir, Some(&mut s));
    assert_eq!(ran.code, 0);
    let stored = Scan::open(&dir, Settings::default().limits).unwrap();
    assert_eq!(stored.pages().unwrap().len(), 2);
    assert!(
        stored
            .pages()
            .unwrap()
            .iter()
            .all(|p| p.url != "https://a.test/varnelle")
    );
}
