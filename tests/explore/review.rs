use super::*;

#[test]
fn five_pages() {
    let mut s = site();
    s.add(ROB, 200, "User-agent: *\nCrawl-delay: 2\nDisallow: /hidden");
    s.add(
        "a.test/three",
        200,
        "<a href=/four>4</a><a href=/hidden>x</a>",
    );
    s.add("a.test/four", 200, "end");
    let r = s.run(opts());
    assert_eq!((r.documents, r.failures, s.dns.len()), (5, 1, 6));
    assert_eq!(
        s.log.iter().map(|x| x.1).collect::<Vec<_>>(),
        [0, 2000, 4000, 6000, 8000, 10000]
    );
    assert_eq!(s.ports, [443]);
}
#[test]
fn ports() {
    let mut s = site();
    s.add("a.test:8443/", 200, "other origin");
    s.add("a.test:8443/one", 200, "other page");
    let mut o = opts();
    o.depth = 0;
    o.fetch.allowed.push(("https".into(), 8443));
    explore(
        &[
            A,
            "https://a.test:8443/",
            "https://a.test/one",
            "https://a.test:8443/one",
        ],
        0,
        o,
        &mut s,
        |_| {},
    )
    .unwrap();
    assert_eq!(s.ports, [443, 8443]);
    assert_eq!(s.dns.len(), 4);
}
#[test]
fn failed_file() {
    let mut s = site();
    s.add(ROB, 500, "");
    let r = explore(&[A, "https://a.test/one"], 0, opts(), &mut s, |_| {}).unwrap();
    assert_eq!(r.failures, 2);
    assert_eq!(s.log, [(ROB.into(), 0)]);
    s.add(ROB, 404, "");
    assert_eq!(s.run(opts()).documents, 3);
}
#[test]
fn url_budget() {
    let mut s = site();
    s.add(
        "a.test/",
        200,
        "<a href=http://a.test/x>X</a><a href=https://a.test:80/x>Y</a><a href=/two>OK</a>",
    );
    let mut o = opts();
    o.pages = 2;
    o.pending = 2;
    let r = s.run(o);
    assert_eq!((r.documents, r.failures, r.overflow), (2, 0, 0));
    assert_eq!((r.scheme, r.port), (1, 1));
}
#[test]
fn sitemap_budget() {
    let mut s = site();
    s.add(
        ROB,
        200,
        "Sitemap: http://a.test/no.xml\nSitemap: https://a.test/m.xml",
    );
    s.add("a.test/", 200, "seed");
    s.add("a.test/m.xml",200,"<urlset><url><loc>http://a.test/x</loc></url><url><loc>https://a.test:8443/y</loc></url><url><loc>https://a.test/two</loc></url></urlset>");
    let mut o = opts();
    o.pages = 2;
    o.sitemaps = Some(SitemapLimits {
        files: 1,
        bytes: 1024,
        entries: 4,
    });
    let r = s.run(o);
    assert_eq!((r.documents, r.failures, r.maps), (2, 0, 1));
    assert_eq!((r.scheme, r.port, r.maps_skipped), (2, 1, 1));
}
#[test]
fn sentences() {
    use Restriction::*;
    for (cause, words) in [
        (Scope, "scope"),
        (HostLimit, "page limit"),
        (Visited, "already"),
        (Deadline, "time"),
        (InvalidSitemap, "sitemap"),
        (Stopped(Stop::Malformed), "malformed"),
        (Stopped(Stop::Overflow), "represent"),
        (Stopped(Stop::OverCeiling), "ceiling"),
        (Stopped(Stop::Status(429)), "HTTP 429"),
    ] {
        let e = FetchError::<std::io::Error> {
            url: A.into(),
            reason: Refusal::Exploration(cause),
        };
        let message = e.to_string();
        assert!(
            message.starts_with(A) && message.contains(words) && !message.contains('('),
            "{message}"
        );
    }
}

#[test]
fn seed_budget() {
    let mut s = site();
    let mut o = opts();
    o.pages = 1;
    o.pending = 1;
    let r = explore(
        &["http://a.test/", "https://a.test:80/", "bad", A],
        0,
        o,
        &mut s,
        |_| {},
    )
    .unwrap();
    assert_eq!(
        (r.attempts, r.documents, r.failures, s.begins),
        (1, 1, 0, 1)
    );
    assert_eq!((r.scheme, r.port, r.invalid_url), (1, 1, 1));
}

#[test]
fn a_step_says_every_page_address_it_went_through() {
    let mut s = Site::default();
    s.add("a.test/", 302, "/mid");
    s.add("a.test/mid", 302, "/new");
    s.add("a.test/new", 200, "<a href=/gone>x</a><a href=/back>y</a>");
    s.add("a.test/back", 302, "/new");
    let mut x = Explorer::new(&[A], 0, opts(), &mut s).unwrap();
    assert!(x.hops().is_empty());
    let mut steps = vec![];
    loop {
        let oldest = x.pending().next().map(|c| c.id);
        let Some(id) = oldest else { break };
        let event = x.step(id).unwrap();
        steps.push((matches!(event, Event::Page(_)), x.hops().to_vec()));
    }
    // Robots files are not pages; an address already tried is not gone through again.
    assert_eq!(
        steps,
        [
            (
                true,
                vec![A.to_owned(), format!("{A}mid"), format!("{A}new")]
            ),
            (false, vec![format!("{A}gone")]),
            (false, vec![format!("{A}back")]),
        ]
    );
}
