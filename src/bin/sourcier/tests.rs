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
            "/robots.txt" => (200, "X", ""),
            "/a" => (302, "Location", "/b"),
            "/b" => (200, "Content-Type", "text/plain; charset=latin1"),
            _ => panic!(),
        };
        let robots = r.path == "/robots.txt";
        self.0.push(r);
        if let Some(e) = self.1 {
            return Err(e);
        }
        Ok(Response {
            status,
            headers: vec![(key.into(), value.as_bytes().to_vec())],
            body: if robots {
                b"Content-Signal: search=no".to_vec()
            } else {
                vec![233]
            },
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
    super::output::emit(&mut out, &mut vec![], &doc, &chain).unwrap();
    Ok(String::from_utf8(out).unwrap())
}

fn check_limits(input: &str, expected: [usize; 10], allowed: &[(&str, u16)]) {
    let super::Args::Fetch {
        limits: l,
        timeout,
        time,
        ..
    } = super::args::parse(input.split_whitespace().map(Into::into)).unwrap()
    else {
        panic!()
    };
    let e = l.extract;
    assert_eq!(
        [
            e.page,
            e.url,
            e.passage,
            e.depth,
            e.tag,
            l.redirects,
            l.robots,
            l.addresses,
            l.headers,
            timeout.as_secs() as usize
        ],
        expected
    );
    assert_eq!(
        l.allowed
            .iter()
            .map(|(s, p)| (s.as_str(), *p))
            .collect::<Vec<_>>(),
        allowed
    );
    assert_eq!(time, None);
}

#[test]
fn options() {
    check_limits(
        "fetch u",
        [4194304, 8192, 240, 128, 16384, 5, 512000, 64, 65536, 15],
        &[("https", 443)],
    );
    check_limits(
        "fetch --page-bytes 1 --url-bytes 2 --passage-bytes 4 --depth 5 --tag-bytes 6 \
 --redirects 0 --robots-bytes 512001 --addresses 7 --header-bytes 8 --timeout-seconds 9 \
 --allowed https:443,http:8080 -- u",
        [1, 2, 4, 5, 6, 0, 512001, 7, 8, 9],
        &[("https", 443), ("http", 8080)],
    );
}

#[test]
fn invalid_options() {
    for input in [
        "fetch u --allowed http:65536",
        "fetch u --allowed ftp:80",
        "fetch u --time 9223372036854775808",
        "fetch u --addresses 0",
        "fetch u --passage-bytes 3",
        "fetch u --depth 9999999999999999999999",
        "fetch u --timeout-seconds 0",
        "extract f --time 0",
        "extract f --url u",
        "extract f --url u --time 0 --redirects 1",
        "fetch u --bogus 2",
        "fetch u another",
        "fetch u --allowed http:80,",
        "fetch u --time --depth 1",
    ] {
        assert!(
            super::args::parse(input.split_whitespace().map(Into::into)).is_err(),
            "{input}"
        );
    }
}

#[test]
fn clock_and_write_failure() {
    let mut f = Fake::default();
    let args = super::args::parse(
        ["fetch", "https://example.org/a"]
            .map(Into::into)
            .into_iter(),
    )
    .unwrap();
    let start = super::timestamp().unwrap();
    let (d, chain) = super::document(args, |_| &mut f).unwrap();
    assert!((start..=super::timestamp().unwrap()).contains(&d.retrieved_at));
    let mut short = [0; 27];
    assert!(super::output::emit(&mut short.as_mut_slice(), &mut vec![], &d, &chain).is_err());
}

#[test]
fn sources() {
    for (source, name) in [
        (EncodingSource::Mark, "mark"),
        (EncodingSource::Meta, "meta"),
        (EncodingSource::Xml, "xml"),
    ] {
        let mut d = extract(
            b"page",
            "u",
            0,
            Limits {
                page: 4,
                url: 1,
                passage: 4,
                depth: 8,
                tag: 8,
                links: 10000,
            },
        )
        .unwrap();
        d.encoding.source = source;
        let mut out = vec![];
        super::output::emit(&mut out, &mut vec![], &d, &["u".into()]).unwrap();
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains(&format!(r#""encoding_source":"{name}""#))
        );
    }
}

#[test]
fn robots_tls_message() {
    let mut f = Fake(vec![], Some(NetError::Tls));
    let a = super::args::parse(
        ["fetch", "https://example.org/a"]
            .map(Into::into)
            .into_iter(),
    )
    .unwrap();
    let failure = super::document(a, |_| &mut f).unwrap_err();
    assert_eq!(failure.0, 4);
    assert_eq!(
        failure.1,
        "the TLS handshake failed while fetching robots.txt"
    );
}

#[test]
fn indexing_notice() {
    let mut t = Fake::default();
    let args = super::args::parse(
        ["fetch", "https://example.org/a"]
            .into_iter()
            .map(Into::into),
    )
    .unwrap();
    let (doc, chain) = super::document(args, |_| &mut t).unwrap();
    assert!(doc.no_index);
    let mut out = vec![];
    let mut err = vec![];
    super::output::emit(&mut out, &mut err, &doc, &chain).unwrap();
    assert_eq!(
        err,
        b"sourcier: Content-Signal: search=no. Do not index this page.\n"
    );
    assert!(!String::from_utf8(out).unwrap().contains("no_index"));
}

#[test]
fn ai_refusal_sentences() {
    for (signal, expected) in [
        (
            false,
            "sourcier: the site's robots.txt refuses AI agents: group GPTBot.\n",
        ),
        (
            true,
            "sourcier: the site's robots.txt refuses AI agents: Content-Signal: ai-input=no in the group for GPTBot.\n",
        ),
    ] {
        let failure = super::Failure::from(FetchError {
            url: "https://example.org/a?private".into(),
            reason: Refusal::AiRefused {
                group: "GPTBot",
                signal,
            },
        });
        let mut err = vec![];
        assert_eq!(failure.report(&mut err), std::process::ExitCode::from(3));
        assert_eq!(String::from_utf8(err).unwrap(), expected);
    }
}
