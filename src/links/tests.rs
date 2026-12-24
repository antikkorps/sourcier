use super::*;

#[test]
fn stops_resolving_at_the_first_overflow() {
    let target = Target {
        href: String::new(),
        nofollow: false,
    };
    let url = Url::parse("https://e.test/x").unwrap();
    let limits = Limits {
        page: 2 * url.as_str().len() - 1,
        url: 128,
        passage: 4,
        depth: 4,
        attributes: 128,
        links: 3,
    };
    let mut resolved = (0..3).map(|_| {
        let span = Span {
            target: &target,
            start: 0,
            end: 1,
        };
        (span, url.clone())
    });
    let result = collect(resolved.by_ref(), "x", limits);
    assert_eq!(resolved.len(), 1);
    assert_eq!(
        result.unwrap_err(),
        ExtractError::TooManyLinks(LinkLimit::UrlBytes)
    );
}
