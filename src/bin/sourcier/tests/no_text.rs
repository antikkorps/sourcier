use super::*;

const EMPTY: &str = include_str!("../../../../tests/cli/no-text.html");
const NOTICE: &str = "sourcier: the page holds no text. Its content may be put in by a script, which this tool does not run.\n";
const SEARCH_NO: &str = "sourcier: Content-Signal: search=no. Do not index this page.\n";
const DOCUMENT: &str = concat!(
    r#"{"schema":"sourcier-v2","type":"document","url":"https://example.org/b","chain":["https://example.org/a","https://example.org/b"],"title":"","retrieved_at":7,"page_sha256":"de00308c2845585be63605d191a73ed18ad8d55a23a89da0a41414ef063252f5","encoding":"UTF-8","encoding_source":"default","kind":"html","text_bytes":0,"after":"","links_too_long":0}"#,
    "\n",
);

fn fetched(body: &'static str, search_no: bool) -> (Document, Vec<String>) {
    let args = crate::args::parse(
        ["fetch", "https://example.org/a", "--time", "7"]
            .into_iter()
            .map(Into::into),
    )
    .unwrap();
    let mut fake = Fake(vec![], None, Some((body, search_no)));
    crate::document(args, |_| &mut fake).unwrap()
}

#[test]
fn empty_fetch_is_reported_without_changing_the_document() {
    let (doc, chain) = fetched(EMPTY, false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    crate::output::emit(&mut out, &mut err, &doc, &chain).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), DOCUMENT);
    assert_eq!(String::from_utf8(err).unwrap(), NOTICE);
}

#[test]
fn fetch_with_text_has_no_empty_page_notice() {
    let (doc, chain) = fetched("<p>Some text.</p>", false);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    crate::output::emit(&mut out, &mut err, &doc, &chain).unwrap();
    assert_eq!(doc.extracted_text, "Some text.");
    assert!(!doc.passages.is_empty());
    assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
}

#[test]
fn empty_fetch_notice_follows_search_no_even_if_stdout_fails() {
    let (doc, chain) = fetched(EMPTY, true);
    for broken in [false, true] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let result = if broken {
            crate::output::emit(&mut [].as_mut_slice(), &mut err, &doc, &chain)
        } else {
            crate::output::emit(&mut out, &mut err, &doc, &chain)
        };
        assert_eq!(result.is_err(), broken);
        if !broken {
            assert_eq!(String::from_utf8(out).unwrap(), DOCUMENT);
        }
        assert_eq!(
            String::from_utf8(err).unwrap(),
            format!("{SEARCH_NO}{NOTICE}")
        );
    }
}
