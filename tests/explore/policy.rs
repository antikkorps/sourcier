use super::*;
#[test]
fn scope() {
    for path in [ROB, "a.test/"] {
        let mut s = site();
        s.add(path, 302, B);
        let r = s.run(opts());
        assert_eq!(r.failures, 1);
        assert_eq!(s.dns, ["a.test"]);
    }
}
#[test]
fn pacing() {
    let mut s = site();
    s.add(
        ROB,
        200,
        "User-agent: *\nCrawl-delay: 15\nUser-agent: Sourcier\nCrawl-delay: 1.5001\nCrawl-delay: 1",
    );
    s.add("a.test/one", 429, "");
    let r = s.run(opts());
    assert_eq!(
        s.log.iter().map(|x| x.1).collect::<Vec<_>>(),
        [0, 1501, 3002]
    );
    assert_eq!(r.stopped.len(), 1);
}
#[test]
fn retire() {
    for (status, body) in [
        (429, ""),
        (503, ""),
        (200, "NaN"),
        (200, "31536000"),
        (200, "18446744073709551616"),
    ] {
        let mut s = site();
        s.add(ROB, status, &format!("User-agent: *\nCrawl-delay: {body}"));
        let r = s.run(opts());
        assert_eq!(s.log.len(), 1);
        assert_eq!(r.stopped.len(), 1);
    }
}
#[test]
fn deadline() {
    for latency in [0, 600, 1000] {
        let mut s = site();
        s.latency = Duration::from_millis(latency);
        let mut o = opts();
        o.budget = Duration::from_secs(1);
        assert_eq!(s.run(o).end, End::Time);
        assert!(s.log.len() <= 1);
        if latency == 0 {
            assert_eq!(s.now, Duration::ZERO);
        }
    }
}
#[test]
fn mixed_and_named_scope() {
    let mut s = site();
    let mut o = opts();
    o.scope = Scope::Hosts(vec!["A.TEST.".into(), "mixed.test".into()]);
    let mut reasons = vec![];
    explore(&[B, "https://mixed.test/", A], 0, o, &mut s, |e| {
        if let Event::Failure(f) = e {
            reasons.push(f.reason)
        }
    })
    .unwrap();
    assert!(matches!(
        reasons[..],
        [
            Refusal::Exploration(Restriction::Scope),
            Refusal::NonPublic,
            Refusal::Status(404)
        ]
    ));
    assert!(s.log.iter().all(|(p, _)| p.starts_with("a.test/")));
}
#[test]
fn delay_never_weakens_path_rules() {
    let mut s = site();
    s.add(
        ROB,
        200,
        "User-agent: sourcier\nCrawl-delay: 2\nUser-agent: other\nDisallow: /",
    );
    assert!(fetch(A, 0, &opts().fetch, &mut s).is_err());
    assert_eq!(s.log.len(), 1);
    assert_eq!(s.run(opts()).documents, 0);
}

#[test]
fn host_keeps_longer_delay_across_origins() {
    let mut s = site();
    s.add(ROB, 200, "User-agent: *\nCrawl-delay: 5");
    s.add(
        "a.test:8443/robots.txt",
        200,
        "User-agent: *\nCrawl-delay: 2",
    );
    s.add("a.test:8443/", 200, "second origin");
    let mut o = opts();
    o.depth = 0;
    o.fetch.allowed.push(("https".into(), 8443));

    let report = explore(&[A, "https://a.test:8443/"], 0, o, &mut s, |_| {}).unwrap();
    assert_eq!(report.documents, 2);
    assert_eq!(
        s.log,
        [
            (ROB.into(), 0),
            ("a.test/".into(), 5_000),
            ("a.test:8443/robots.txt".into(), 10_000),
            ("a.test:8443/".into(), 15_000),
        ]
    );
}
