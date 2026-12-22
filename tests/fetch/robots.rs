use super::*;
fn check(data: &[u8], cut: bool, allowed: bool) {
    let mut f = fake(vec![
        Response {
            body: data.into(),
            cut,
            ..reply(200)
        },
        html(),
    ]);
    let r = fetch(URL, 0, &limits(), &mut f);
    if allowed {
        r.unwrap();
    } else {
        assert_eq!(r.unwrap_err().reason, Disallowed);
        assert_eq!(f.gets.len(), 1);
    }
}
#[test]
fn groups() {
    for rules in [
        "\u{feff}User-agent: *\r\nDisallow: /\r\n",
        "User-agent: sourcier\nAllow: /\nUser-agent: x\nAllow: /p\nUser-Agent: SOURCIER\nDisallow: /p$ # comment",
        "User-agent: x\nUser-agent: *\nDisallow: /*p$",
        "User-agent: *\nDisallow: /%70",
    ] {
        check(rules.as_bytes(), false, false);
    }
    for rules in [
        "",
        "User-agent: *\nDisallow: /\nUser-agent: Sourcier\nAllow: /",
        "User-agent: *\nDisallow: /p\nAllow: /p",
        "User-agent: *\nDisallow: /p%2F",
        "User-agent: *\nDisallow: /$",
    ] {
        check(rules.as_bytes(), false, true);
    }
    check(b"User-agent: *\n\xff\nDisallow: /", false, false);
    check(b"User-agent: *\nDisallow: /", true, true);
    let mut big = vec![b'#'; 512001];
    big.extend(b"\nUser-agent: *\nDisallow: /\n");
    check(&big, false, true);
}
#[test]
fn robots_redirects() {
    for count in [5, 6] {
        let mut v = vec![redirect("https://b.test/r"); count];
        v.extend([reply(404), html()]);
        let mut f = fake(v);
        let mut l = limits();
        l.redirects = 0;
        assert_eq!(fetch(URL, 0, &l, &mut f).is_ok(), count == 5);
        assert_eq!(f.calls.iter().filter(|s| *s == "b.test").count(), 1);
    }
    let mut f = fake(vec![
        redirect("https://b.test/r"),
        Response {
            body: b"User-agent: *\nDisallow: /p".to_vec(),
            ..reply(200)
        },
    ]);
    assert_eq!(reason(URL, &limits(), &mut f), Disallowed);
}
#[test]
fn closed() {
    for v in [
        vec![],
        vec![reply(503)],
        vec![reply(204)],
        vec![redirect("https://127.1")],
    ] {
        let mut f = fake(v);
        assert!(matches!(reason(URL, &limits(), &mut f), Robots(_)));
        assert_eq!(f.gets.len(), 1);
    }
}
#[test]
fn patterns() {
    for (target, rule, denied) in [
        ("/a%2fb", "/a/b", false),
        ("/a%2fb", "/a%2Fb", true),
        ("/abbbc", "/a*b*b*c$", true),
        ("/abbbc", "/a*d*c$", false),
        ("/a?b", "/a$", false),
        ("/a?b", "/*?b$", true),
        ("/caf%C3%A9", "/café", true),
        ("/a*b", "/a%2Ab", true),
        ("/a$b", "/a%24b", true),
    ] {
        let r = Response {
            body: format!("User-agent: *\nDisallow: {rule}").into_bytes(),
            ..reply(200)
        };
        let mut f = fake(vec![r, html()]);
        let result = fetch(&format!("https://a.test{target}"), 1, &limits(), &mut f);
        assert_eq!(result.is_err(), denied, "{target} {rule}");
    }
}
#[test]
fn precedence() {
    check(b"User-agent: *\nDisallow: /p\nAllow: /", false, false);
    check(b"User-agent: *\nAllow: /p\nDisallow: /p", false, true);
    check(b"User-agent: *\nDisallow: /\nAllow: /p", true, false);
    check(
        b"User-agent: *\nDisallow: /p\nUser-agent: sourcier\nAllow: /",
        false,
        true,
    );
}
