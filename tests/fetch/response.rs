use super::*;
#[test]
fn reject() {
    for (r, e) in [
        (reply(201), Status(201)),
        (reply(200), MediaType),
        (
            Response {
                cut: true,
                ..html()
            },
            Extract(ExtractError::PageTooLarge),
        ),
    ] {
        assert_eq!(reason(URL, &limits(), &mut fake(vec![reply(404), r])), e);
    }
}
#[test]
fn reject_headers() {
    for (name, value, e) in [
        ("Content-Encoding", "gzip", Encoding),
        (
            "Content-Type",
            "text/html; charset=bad label",
            InvalidHeader,
        ),
        ("Content-Length", "1,2", InvalidHeader),
        ("Content-Type", "text/html,text/plain", InvalidHeader),
        ("Content-Type", "text/markdown", MediaType),
        ("Content-Type", "application/json", MediaType),
    ] {
        let mut r = html();
        r.headers = vec![(name.into(), value.into())];
        assert_eq!(reason(URL, &limits(), &mut fake(vec![reply(404), r])), e);
    }
    let mut r = html();
    r.headers
        .push(("content-type".into(), b"text/html".to_vec()));
    assert_eq!(
        reason(URL, &limits(), &mut fake(vec![reply(404), r])),
        InvalidHeader
    );
}
#[test]
fn header_cap() {
    let mut l = limits();
    l.headers = 1;
    assert_eq!(
        reason(URL, &l, &mut fake(vec![reply(404), html()])),
        HeadersTooLarge
    );
}
#[test]
fn document() {
    let mut r = html();
    r.headers[0].1 = b"Application/XHTML+XML; charset=\"UTF-8\"".to_vec();
    let mut f = fake(vec![reply(404), redirect(URL), reply(404), r]);
    let mut l = limits();
    l.allowed.push(("http".into(), 80));
    let d = fetch_and_extract("http://x.test", 99, &l, &mut f).unwrap();
    assert_eq!(d.kind, PageKind::Html);
    assert_eq!(d.encoding.source, EncodingSource::Header);
    assert_eq!(d.url, URL);
    assert_eq!(d.retrieved_at, 99);
    assert_eq!(d.extracted_text, "hello");
}
#[test]
fn boundaries() {
    let mut l = limits();
    assert_eq!((l.headers, l.addresses), (65536, 64));
    l.extract.page = 5;
    l.headers = 25;
    let mut f = fake(vec![reply(404), html()]);
    fetch(URL, 1, &l, &mut f).unwrap();
    l.extract.page = 4;
    assert_eq!(
        reason(URL, &l, &mut fake(vec![reply(404), html()])),
        Extract(ExtractError::PageTooLarge)
    );
}
#[test]
fn legacy_header() {
    let mut r = html();
    r.headers[0].1 = b"text/html; charset=\"latin1\"".to_vec();
    r.body = include_bytes!("../pages/conflict.html").to_vec();
    let mut f = fake(vec![reply(404), r]);
    assert_eq!(
        fetch_and_extract(URL, 1, &limits(), &mut f)
            .unwrap()
            .extracted_text,
        "€"
    );
}

#[test]
fn syntax_before_bom() {
    for label in [
        "",
        "\"\"",
        "x/y",
        "a; charset=b",
        "\u{a0}utf8",
        "\"utf-8",
        "a=b",
    ] {
        let mut r = html();
        r.headers[0].1 = format!("text/html; charset={label}").into_bytes();
        r.body = include_bytes!("../pages/marked.html").to_vec();
        assert_eq!(
            reason(URL, &limits(), &mut fake(vec![reply(404), r])),
            InvalidHeader,
            "{label:?}"
        );
    }
}
#[test]
fn only_extraction_resolves_labels() {
    let mut r = html();
    r.headers[0].1 = b"text/html; charset=unknown".to_vec();
    let mut f = fake(vec![reply(404), r]);
    let page = fetch(URL, 1, &limits(), &mut f).unwrap();
    assert_eq!(page.charset.as_deref(), Some("unknown"));
    assert_eq!(
        extract_with_charset(
            &page.bytes,
            URL,
            1,
            limits().extract,
            page.charset.as_deref()
        )
        .unwrap_err(),
        ExtractError::UnsupportedEncoding
    );
    let mut r = html();
    r.headers[0].1 = b"text/html; charset=utf-7".to_vec();
    r.body = include_bytes!("../pages/marked.html").to_vec();
    let mut f = fake(vec![reply(404), r]);
    assert_eq!(
        fetch_and_extract(URL, 1, &limits(), &mut f)
            .unwrap()
            .encoding
            .source,
        EncodingSource::Mark
    );
}

#[test]
fn plain_after_redirect() {
    let mut r = html();
    r.headers[0].1 = b"Text/PLAIN; charset=\"latin1\"".to_vec();
    r.body = b"<b>\x80\r\n  x".to_vec();
    let mut f = fake(vec![reply(404), redirect("/file"), r]);
    let p = fetch(URL, 7, &limits(), &mut f.clone()).unwrap();
    assert_eq!(p.kind, PageKind::Text);
    assert_eq!(p.charset.as_deref(), Some("latin1"));
    let d = fetch_and_extract(URL, 7, &limits(), &mut f).unwrap();
    assert_eq!(d.kind, p.kind);
    assert_eq!(d.url, "https://a.test/file");
    assert_eq!(d.extracted_text, "<b>€\n  x");
    assert!(d.passages[0].preformatted);
}

#[test]
fn plain_charset() {
    let mut r = html();
    r.headers[0].1 = b"text/plain; charset=unknown".to_vec();
    let mut f = fake(vec![reply(404), r.clone()]);
    assert_eq!(
        fetch(URL, 1, &limits(), &mut f.clone())
            .unwrap()
            .charset
            .as_deref(),
        Some("unknown")
    );
    assert_eq!(
        fetch_and_extract(URL, 1, &limits(), &mut f)
            .unwrap_err()
            .reason,
        Extract(ExtractError::UnsupportedEncoding)
    );
    r.headers[0].1 = b"text/plain; charset=a b".to_vec();
    r.body = include_bytes!("../pages/marked.html").to_vec();
    assert_eq!(
        reason(URL, &limits(), &mut fake(vec![reply(404), r])),
        InvalidHeader
    );
}

#[test]
fn links_use_final_url_without_requests() {
    let mut r = html();
    r.body = b"<a href=there>go</a>".to_vec();
    let mut f = fake(vec![reply(404), redirect("/dir/file"), r]);
    let d = fetch_and_extract(URL, 1, &limits(), &mut f).unwrap();
    assert_eq!(d.links[0].url, "https://a.test/dir/there");
    assert_eq!(f.calls.len(), 4);
}
