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
                attributes: 16384,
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
    ports: Vec<u16>,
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
        let mut ips = vec!["8.8.8.8".parse().unwrap()];
        if h == "mixed.test" {
            ips.push("127.0.0.1".parse().unwrap());
        }
        Ok(ips)
    }
    fn get(&mut self, r: Request) -> Result<Response, Self::Error> {
        if r.path == "/robots.txt" {
            self.ports.push(r.address.port());
        }
        let key = match r.address.port() {
            443 => r.host + &r.path,
            port => format!("{}:{port}{}", r.host, r.path),
        };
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
mod limits;
mod policy;
mod review;
mod sitemap;
