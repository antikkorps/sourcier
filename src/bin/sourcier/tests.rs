use sourcier::*;
use std::net::IpAddr;
mod no_text;
mod options;
mod transport;
use transport::Fake;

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
        let mut f = Fake(vec![], Some(err), None);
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
                attributes: 8,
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
    let mut f = Fake(vec![], Some(NetError::Tls), None);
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
