use Refusal::*;
use sourcier::*;
use std::net::IpAddr;
mod response;
mod robots;
const URL: &str = "https://a.test/p";
fn limits() -> FetchLimits {
    FetchLimits::new(
        Limits {
            page: 100,
            url: 256,
            passage: 40,
            depth: 20,
            tag: 80,
        },
        2,
    )
}
#[derive(Default, Clone)]
struct Fake {
    answers: Option<Vec<IpAddr>>,
    replies: std::collections::VecDeque<Response>,
    calls: Vec<String>,
    gets: Vec<Request>,
}
impl Transport for Fake {
    type Error = std::fmt::Error;
    fn resolve(&mut self, host: &str) -> Result<Vec<IpAddr>, Self::Error> {
        self.calls.push(host.into());
        Ok(self
            .answers
            .take()
            .unwrap_or_else(|| vec!["8.8.8.8".parse().unwrap()]))
    }
    fn get(&mut self, r: Request) -> Result<Response, Self::Error> {
        self.calls.push(format!("{}{}", r.host, r.path));
        self.gets.push(r);
        self.replies.pop_front().ok_or(std::fmt::Error)
    }
}
fn reply(status: u16) -> Response {
    Response {
        status,
        headers: vec![],
        body: vec![],
        cut: false,
    }
}
fn redirect(to: &str) -> Response {
    Response {
        headers: vec![("Location".into(), to.into())],
        ..reply(302)
    }
}
fn html() -> Response {
    Response {
        headers: vec![("Content-Type".into(), b"text/html".to_vec())],
        body: b"hello".to_vec(),
        ..reply(200)
    }
}
fn fake(r: Vec<Response>) -> Fake {
    Fake {
        replies: r.into(),
        ..Fake::default()
    }
}
fn reason(url: &str, l: &FetchLimits, f: &mut Fake) -> Refusal<std::fmt::Error> {
    fetch(url, 1, l, f).unwrap_err().reason
}
#[test]
fn gate() {
    let mut f = Fake::default();
    for (s, e) in [
        ("ftp://x", Scheme),
        ("http://x", Scheme),
        ("https://", InvalidUrl),
        ("https://u:p@x", Credentials),
        ("https://x:80", Port),
    ] {
        assert_eq!(reason(s, &limits(), &mut f), e);
    }
    let mut l = limits();
    l.extract.url = 18;
    for s in ["https://a.test/é", "https://a.test/long"] {
        assert_eq!(reason(s, &l, &mut f), Extract(ExtractError::UrlTooLong));
    }
    l.robots = 511999;
    assert_eq!(
        reason(URL, &l, &mut f),
        Extract(ExtractError::InvalidLimits)
    );
    assert!(f.calls.is_empty());
}
#[test]
fn addresses() {
    let mut f = Fake::default();
    for h in [
        "2130706433",
        "0x7f.1",
        "127.1",
        "0177.0.1",
        "%31%32%37.1",
        "127.0.0.1.",
        "[::1]",
        "[::ffff:7f00:1]",
        "[64:ff9b::a00:1]",
        "[2002:c0a8:101::]",
        "[fc00::]",
        "[fe80::1]",
        "[2001:db8::1]",
        "[3fff:fff::]",
        "[2001:1::1]",
        "[ff02::1]",
        "[::]",
        "[64:ff9b:1::1]",
        "0",
        "10.255.255.255",
        "100.127.255.255",
        "169.254.1.1",
        "172.31.255.255",
        "192.0.0.9",
        "192.0.2.1",
        "192.88.99.1",
        "192.168.1.1",
        "198.19.255.255",
        "198.51.100.1",
        "203.0.113.1",
        "224.0.0.0",
        "255.255.255.255",
    ] {
        assert_eq!(
            reason(&format!("https://{h}"), &limits(), &mut f),
            NonPublic,
            "{h}"
        );
    }
    assert!(f.calls.is_empty());
    for h in [
        "8.8.8.8",
        "[2606:4700::1]",
        "[64:ff9b::808:808]",
        "[2002:808:808::]",
        "[::ffff:808:808]",
    ] {
        let mut f = fake(vec![reply(404), html()]);
        fetch(&format!("https://{h}"), 1, &limits(), &mut f).unwrap();
        assert_eq!(f.calls.len(), 2);
    }
}
#[test]
fn answers() {
    let mut f = Fake::default();
    let a = "1.1.1.1".parse().unwrap();
    let b = "::1".parse().unwrap();
    for (v, e) in [
        (vec![a, b], NonPublic),
        (vec![b, a], NonPublic),
        (vec![], Empty),
        (vec![a; 65], TooMany),
    ] {
        f.answers = Some(v);
        assert_eq!(reason(URL, &limits(), &mut f), e);
    }
    assert!(f.gets.is_empty());
}
#[test]
fn replay() {
    let mut f = fake(vec![reply(404), redirect("../q?x#z"), reply(404), html()]);
    f.answers = Some(vec!["1.1.1.1".parse().unwrap()]);
    let mut g = f.clone();
    let p = fetch(URL, 7, &limits(), &mut f).unwrap();
    assert_eq!(p, fetch(URL, 7, &limits(), &mut g).unwrap());
    assert_eq!(p.chain, [URL, "https://a.test/q?x"]);
    assert_eq!(p.url, p.chain[1]);
    assert_eq!(p.retrieved_at, 7);
    assert_eq!(p.bytes, b"hello");
    assert_eq!(f.calls, g.calls);
    assert_eq!(f.gets, g.gets);
    assert_eq!(
        f.calls,
        [
            "a.test",
            "a.test/robots.txt",
            "a.test/p",
            "a.test/robots.txt",
            "a.test/q?x"
        ]
    );
    for r in f.gets {
        assert_eq!(r.address, "1.1.1.1:443".parse().unwrap());
        assert_eq!(r.scheme, "https");
        assert_eq!(r.limit, if r.path == "/robots.txt" { 512000 } else { 100 });
        assert_eq!(
            r.headers,
            [
                (
                    "User-Agent",
                    "sourcier/0.0.0 (+https://github.com/antikkorps/sourcier)"
                ),
                ("Accept", "text/html"),
                ("Accept-Encoding", "identity")
            ]
        );
    }
}
#[test]
fn hops() {
    let mut l = limits();
    l.allowed.push(("http".into(), 80));
    for (to, e) in [
        ("http://a.test", Downgrade),
        ("https://127.1", NonPublic),
        ("https://b:9", Port),
        ("https://[", InvalidLocation),
        ("https://me@x", Credentials),
    ] {
        let mut f = fake(vec![reply(404), redirect(to)]);
        let err = fetch(URL, 0, &l, &mut f).unwrap_err();
        assert_eq!(err.reason, e);
        if e == Port {
            assert_eq!(err.url, "https://b:9/");
        }
        assert_eq!(f.gets.len(), 2);
    }
    assert_eq!(
        reason(URL, &l, &mut fake(vec![reply(404), reply(301)])),
        MissingLocation
    );
    let mut f = fake((0..3).flat_map(|_| [reply(404), redirect("#x")]).collect());
    assert_eq!(reason(URL, &l, &mut f), RedirectLimit);
    assert_eq!(f.gets.len(), 6);
}
