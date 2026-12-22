use sourcier::*;
use std::{collections::BTreeMap, net::IpAddr, time::Duration};
const A: &str = "https://a.test/";
const B: &str = "https://b.test/";
const ROB: &str = "a.test/robots.txt";
fn opts() -> ExploreOptions {
    ExploreOptions::new(
        FetchLimits::new(
            Limits {
                page: 4 << 20,
                url: 8192,
                passage: 512,
                depth: 64,
                tag: 16384,
                links: 12000,
            },
            5,
        ),
        10,
        Duration::from_secs(60),
    )
}
#[derive(Default)]
struct Site {
    routes: BTreeMap<String, Response>,
    dns: Vec<String>,
    log: Vec<(String, u128)>,
    now: Duration,
    begins: usize,
    latency: Duration,
}
impl Site {
    fn add(&mut self, path: &str, status: u16, body: &str) {
        let headers = if status == 302 {
            vec![("Location".into(), body.as_bytes().into())]
        } else {
            vec![(
                "Content-Type".into(),
                if path.ends_with(".xml") {
                    b"application/xml".to_vec()
                } else {
                    b"text/html".to_vec()
                },
            )]
        };
        self.routes.insert(
            path.into(),
            Response {
                status,
                headers,
                body: body.as_bytes().into(),
                cut: false,
            },
        );
    }
    fn run(&mut self, o: ExploreOptions) -> Report {
        explore(&[A], 0, o, self, |_| {}).unwrap()
    }
}
impl Transport for Site {
    type Error = std::io::Error;
    fn resolve(&mut self, h: &str) -> Result<Vec<IpAddr>, Self::Error> {
        self.dns.push(h.into());
        self.now += self.latency;
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }
    fn get(&mut self, r: Request) -> Result<Response, Self::Error> {
        let key = r.host + &r.path;
        self.log.push((key.clone(), self.now.as_millis()));
        self.now += self.latency;
        Ok(self.routes.get(&key).cloned().unwrap_or(Response {
            status: 404,
            headers: vec![],
            body: vec![],
            cut: false,
        }))
    }
}
impl ExploreTransport for Site {
    fn elapsed(&self) -> Duration {
        self.now
    }
    fn begin_page(&mut self, _: Duration) {
        self.begins += 1;
    }
    fn wait_until(&mut self, t: Duration) -> Result<(), Self::Error> {
        assert!(t > self.now);
        self.now = t;
        Ok(())
    }
}
fn site() -> Site {
    let mut s = Site::default();
    s.add(
        "a.test/",
        200,
        "<a href=/one>1</a><a href=/two>2</a><a rel=nofollow href=/skip>X</a>",
    );
    s.add("a.test/one", 200, "<a href=/>loop</a><a href=/three>3</a>");
    s.add("a.test/two", 200, "second");
    s.add("b.test/", 200, "other");
    s
}
#[test]
fn traversal() {
    let mut s = site();
    let mut urls = vec![];
    let r = explore(&[A, B], 42, opts(), &mut s, |e| {
        if let Event::Page(d) = e {
            assert_eq!(d.retrieved_at, 42);
            urls.push(d.url)
        }
    })
    .unwrap();
    assert_eq!(urls, [A, B, "https://a.test/one", "https://a.test/two"]);
    assert_eq!((r.attempts, r.failures, s.begins), (5, 1, 5));
    assert_eq!(s.dns.len(), 5);
    let mut repeat = site();
    explore(&[A, B], 42, opts(), &mut repeat, |_| {}).unwrap();
    assert_eq!(repeat.log, s.log);
}
#[test]
fn manual() {
    let mut s = site();
    let mut x = Explorer::new(&[A], 0, opts(), &mut s).unwrap();
    assert!(matches!(x.step(0), Some(Event::Page(_))));
    assert_eq!(x.pending().count(), 2);
    assert!(x.discard(1));
    assert!(matches!(x.step(2),Some(Event::Page(d)) if d.extracted_text=="second"));
    assert_eq!(x.finish().discarded, 1);
}
#[test]
fn bounds() {
    let mut o = opts();
    o.pending = 9;
    assert!(Explorer::new(&[A], 0, o, &mut site()).is_err());
    let mut o = opts();
    o.pages = 1;
    o.pending = 1;
    let r = site().run(o);
    assert_eq!((r.end, r.pending, r.overflow), (End::Pages, 1, 1));
    let mut o = opts();
    o.depth = 0;
    assert_eq!(site().run(o).too_deep, 2);
    let mut o = opts();
    o.per_host = 1;
    assert_eq!(site().run(o).host_limit, 2);
}
#[test]
fn aliases() {
    let mut s = site();
    s.add(
        "a.test/",
        200,
        "<a href='https://A.test.:443/#x'>x</a><a href=/a/x>a</a><a href=/b/x>b</a>",
    );
    for p in ["a.test/a/x", "a.test/b/x"] {
        s.add(p, 200, "<a href=y>y</a>");
    }
    let r = s.run(opts());
    assert_eq!((r.documents, r.duplicates, r.failures), (2, 1, 2));
}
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
        [0, 1501, 3002, 4503]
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
fn maps() {
    let mut s = site();
    s.add(ROB, 200, "Sitemap: https://a.test/i.xml");
    s.add(
        "a.test/i.xml",
        200,
        "<sitemapindex><sitemap><loc>https://a.test/m.xml</loc></sitemap></sitemapindex>",
    );
    s.add("a.test/m.xml",200,"<urlset xmlns='http://www.sitemaps.org/schemas/sitemap/0.9'><url><loc>https://a.test/p?a&amp;b</loc></url></urlset>");
    let mut o = opts();
    o.sitemaps = Some(SitemapLimits {
        files: 3,
        bytes: 1024,
        entries: 4,
    });
    let r = s.run(o);
    assert_eq!(r.maps, 2);
    assert_eq!(
        s.log
            .iter()
            .skip(1)
            .step_by(2)
            .map(|p| p.0.as_str())
            .collect::<Vec<_>>(),
        [
            "a.test/",
            "a.test/i.xml",
            "a.test/m.xml",
            "a.test/one",
            "a.test/two",
            "a.test/p?a&b",
            "a.test/three"
        ]
    );
}
mod limits;
mod sitemap;
