use sourcier::*;
use std::net::IpAddr;
#[derive(Default)]
struct Fake(Vec<Request>, Option<NetError>);
impl Transport for &mut Fake {
    type Error = NetError;
    fn resolve(&mut self, _: &str) -> Result<Vec<IpAddr>, NetError> {
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }
    fn get(&mut self, r: Request) -> Result<Response, NetError> {
        let (status, key, value) = match r.path.as_str() {
            "/robots.txt" => (404, "X", ""),
            "/a" => (302, "Location", "/b"),
            "/b" => (200, "Content-Type", "text/plain; charset=latin1"),
            _ => panic!(),
        };
        self.0.push(r);
        if let Some(e) = self.1 {
            return Err(e);
        }
        Ok(Response {
            status,
            headers: vec![(key.into(), value.as_bytes().to_vec())],
            body: vec![233],
            cut: false,
        })
    }
}
#[test]
fn redirect() {
    let mut f = Fake::default();
    let json = fetch(
        &[
            "fetch",
            "http://example.org/a",
            "--allowed",
            "http:80",
            "--time",
            "-7",
            "--page-bytes",
            "50",
            "--header-bytes",
            "300",
            "--robots-bytes",
            "520000",
        ],
        &mut f,
    )
    .unwrap();
    assert!(json.contains(
        r#""url":"http://example.org/b","chain":["http://example.org/a","http://example.org/b"]"#
    ));
    assert!(json.contains(r#""retrieved_at":-7"#));
    assert!(json.contains(r#""encoding":"windows-1252","encoding_source":"header","kind":"text""#));
    assert!(json.contains(r#""text":"é","preformatted":true"#));
    assert_eq!(
        f.0.iter()
            .map(|r| (r.path.as_str(), r.limit, r.header_limit))
            .collect::<Vec<_>>(),
        [
            ("/robots.txt", 520000, 300),
            ("/a", 50, 300),
            ("/b", 50, 300)
        ]
    );
}
#[test]
fn nested_errors() {
    for (err, code) in [
        (NetError::Tls, 4),
        (NetError::HeadersTooLarge, 3),
        (NetError::BudgetExpired, 4),
        (NetError::InvalidRequest, 3),
    ] {
        let mut f = Fake(vec![], Some(err));
        assert_eq!(
            fetch(&["fetch", "https://example.org/a"], &mut f),
            Err(code)
        );
    }
}
fn fetch(args: &[&str], t: &mut Fake) -> Result<String, u8> {
    let a = super::args::parse(args.iter().map(Into::into)).unwrap();
    let (doc, chain) = super::document(a, |_| t).map_err(|e| e.0)?;
    let mut out = vec![];
    super::output::emit(&mut out, &doc, &chain).unwrap();
    Ok(String::from_utf8(out).unwrap())
}
