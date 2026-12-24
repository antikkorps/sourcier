mod review;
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
            attributes: 80,
            links: 10000,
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
mod address;
#[test]
fn replay() {
    let mut f = fake(vec![reply(404), redirect("../q?x#z"), html()]);
    f.answers = Some(vec!["1.1.1.1".parse().unwrap()]);
    let mut g = f.clone();
    let p = fetch(URL, 7, &limits(), &mut f).unwrap();
    assert_eq!(p, fetch(URL, 7, &limits(), &mut g).unwrap());
    assert_eq!(p.chain, [URL, "https://a.test/q?x"]);
    assert_eq!(p.url, p.chain[1]);
    assert_eq!(p.retrieved_at, 7);
    assert_eq!(p.kind, PageKind::Html);
    assert_eq!(p.bytes, b"hello");
    assert_eq!(f.calls, g.calls);
    assert_eq!(f.gets, g.gets);
    assert_eq!(
        f.calls,
        ["a.test", "a.test/robots.txt", "a.test/p", "a.test/q?x"]
    );
    for r in f.gets {
        check_request(r);
    }
}
fn check_request(r: Request) {
    assert_eq!(r.address, "1.1.1.1:443".parse().unwrap());
    assert_eq!(r.scheme, "https");
    assert_eq!(r.limit, if r.path == "/robots.txt" { 512000 } else { 100 });
    assert_eq!(
        r.headers,
        [
            (
                "User-Agent",
                concat!(
                    "sourcier/",
                    env!("CARGO_PKG_VERSION"),
                    " (+https://github.com/antikkorps/sourcier)"
                )
            ),
            ("Accept", "text/html, text/plain;q=0.9"),
            ("Accept-Encoding", "identity")
        ]
    );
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
    let mut f = fake(vec![
        reply(404),
        redirect("#x"),
        redirect("#x"),
        redirect("#x"),
    ]);
    assert_eq!(reason(URL, &l, &mut f), RedirectLimit);
    assert_eq!(f.gets.len(), 4);
}
#[test]
fn redirects_recheck_robots() {
    for status in [301, 302, 303, 307, 308] {
        let mut r = redirect("//b.test/private");
        r.status = status;
        let deny = Response {
            body: b"User-agent: *\nDisallow: /private".to_vec(),
            ..reply(200)
        };
        let mut f = fake(vec![reply(404), r, deny]);
        let mut g = f.clone();
        let e = fetch(URL, 7, &limits(), &mut f).unwrap_err();
        assert_eq!(e, fetch(URL, 7, &limits(), &mut g).unwrap_err());
        assert_eq!(f.gets, g.gets);
        assert_eq!(e.url, "https://b.test/private");
        assert_eq!(e.reason, Disallowed);
        assert_eq!(
            f.calls,
            [
                "a.test",
                "a.test/robots.txt",
                "a.test/p",
                "b.test",
                "b.test/robots.txt"
            ]
        );
    }
}
mod ai;
