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
            "text/html; charset=gbk",
            Extract(ExtractError::UnsupportedEncoding),
        ),
        ("Content-Length", "1,2", InvalidHeader),
        ("Content-Type", "text/html,text/plain", InvalidHeader),
        ("Content-Type", "text/plain", MediaType),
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
    let mut r = html();
    r.headers.push(("Date".into(), b"one".to_vec()));
    r.headers.push(("date".into(), b"two".to_vec()));
    assert_eq!(
        reason(URL, &limits(), &mut fake(vec![reply(404), r])),
        InvalidHeader
    );
}
