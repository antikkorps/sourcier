use super::*;

#[test]
fn returning_to_an_origin_rechecks_the_path() {
    let rules = Response {
        body: b"User-agent: *\nDisallow: /hidden".to_vec(),
        ..reply(200)
    };
    let mut f = fake(vec![
        rules,
        redirect("https://a.test:8443/hidden"),
        reply(404),
        redirect("https://A.test:443/hidden"),
        reply(404),
        html(),
    ]);
    let mut l = limits();
    l.allowed.push(("https".into(), 8443));
    assert_eq!(reason(URL, &l, &mut f), Disallowed);
    assert_eq!(
        f.gets
            .iter()
            .map(|r| (r.address.port(), r.path.as_str()))
            .collect::<Vec<_>>(),
        [
            (443, "/robots.txt"),
            (443, "/p"),
            (8443, "/robots.txt"),
            (8443, "/hidden")
        ]
    );
    fetch(URL, 1, &l, &mut f).unwrap();
    assert_eq!(f.gets[4].path, "/robots.txt");
}

#[test]
fn origin_includes_scheme() {
    let mut l = limits();
    l.allowed.push(("http".into(), 443));
    let mut f = fake(vec![reply(404), redirect(URL), reply(503)]);
    assert!(matches!(
        reason("http://a.test:443/p", &l, &mut f),
        Robots(_)
    ));
    assert_eq!(f.gets[2].scheme, "https");
}

#[test]
fn ordinary_headers() {
    let mut r = html();
    for key in ["Date", "Server", "Strict-Transport-Security"] {
        r.headers.push((key.into(), b"one".to_vec()));
        r.headers.push((key.to_lowercase(), b"two".to_vec()));
    }
    fetch(URL, 1, &limits(), &mut fake(vec![reply(404), r])).unwrap();
}

#[test]
fn empty_parameters() {
    let mut r = html();
    r.headers[0].1 = b"text/html; ; charset=utf-8;".to_vec();
    fetch(URL, 1, &limits(), &mut fake(vec![reply(404), r])).unwrap();
}

#[test]
fn comma_in_location() {
    let mut f = fake(vec![
        reply(404),
        redirect("https://b.test/a,b"),
        reply(404),
        html(),
    ]);
    assert_eq!(
        fetch(URL, 1, &limits(), &mut f).unwrap().url,
        "https://b.test/a,b"
    );
}

#[test]
fn singleton_fields() {
    for (key, value) in [
        ("Content-Type", "text/html"),
        ("Content-Encoding", "identity"),
        ("Content-Length", "5"),
        ("Transfer-Encoding", "chunked"),
        ("Location", "/x"),
    ] {
        let mut r = html();
        if key == "Content-Type" {
            r.headers.clear()
        }
        r.headers.push((key.into(), value.into()));
        r.headers.push((key.to_lowercase(), value.into()));
        assert_eq!(
            reason(URL, &limits(), &mut fake(vec![reply(404), r])),
            InvalidHeader,
            "{key}"
        );
    }
}

#[test]
fn wildcard_without_slash() {
    let r = Response {
        body: b"User-agent: *\nDisallow: *.pdf".to_vec(),
        ..reply(200)
    };
    let mut f = fake(vec![r, html()]);
    assert_eq!(
        reason("https://a.test/doc/manual.pdf", &limits(), &mut f),
        Disallowed
    );
    assert_eq!(f.gets.len(), 1);
}

#[test]
fn product_tokens() {
    for (agent, ok) in [
        ("SouRcier/1.0", false),
        ("sourcier-bot", true),
        ("sourcier_bot", true),
        ("sourcier2", false),
    ] {
        let r = Response {
            body: format!("User-agent: {agent}\nDisallow: /").into_bytes(),
            ..reply(200)
        };
        let mut f = fake(vec![r, html()]);
        assert_eq!(fetch(URL, 1, &limits(), &mut f).is_ok(), ok, "{agent}");
        assert_eq!(f.gets.len(), if ok { 2 } else { 1 });
    }
}

#[test]
fn browser_host() {
    let mut f = fake(vec![reply(404), html()]);
    let page = fetch("https:///nohost", 1, &limits(), &mut f).unwrap();
    assert_eq!(page.url, "https://nohost/");
    assert_eq!(f.calls, ["nohost", "nohost/robots.txt", "nohost/"]);
}

#[test]
fn nested_refusal() {
    let mut f = fake(vec![reply(503)]);
    let err = fetch(URL, 1, &limits(), &mut f).unwrap_err();
    assert_eq!(
        err.to_string(),
        "https://a.test/p was blocked by robots.txt because https://a.test/robots.txt returned HTTP status 503"
    );
}
