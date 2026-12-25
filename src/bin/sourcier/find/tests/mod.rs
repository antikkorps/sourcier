use super::args::{Command, command};
mod chains;
mod folder;
mod folder_edge;
mod folder_names;
mod folder_swap;
mod labels;
mod no_text;
mod reading;
mod same;
mod stale;
mod store;
mod usage;
use indexall::{Scan, Settings, Writer};
use sourcier::*;
use std::{
    collections::BTreeMap,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

/// A site that answers from memory, with a clock that only waits move.
#[derive(Default)]
struct Site {
    pages: BTreeMap<&'static str, String>,
    robots: &'static str,
    down: Option<NetError>,
    asked: Vec<String>,
    now: Duration,
    /// What each request costs on the clock.
    slow: Duration,
}
impl Transport for &mut Site {
    type Error = NetError;
    fn resolve(&mut self, _: &str) -> Result<Vec<IpAddr>, NetError> {
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }
    fn get(&mut self, r: Request) -> Result<Response, NetError> {
        self.asked.push(r.path.clone());
        self.now += self.slow;
        if let Some(e) = self.down {
            return Err(e);
        }
        // A body is a page, `->` and where it now is, or `!` and a status.
        let known = self.pages.get(r.path.as_str()).map(String::as_str);
        let (status, name, value, body) = match (r.path.as_str(), known) {
            ("/robots.txt", _) => (200, "Content-Type", "text/plain", self.robots),
            (_, None) => (404, "Content-Type", "text/html", ""),
            (_, Some(to)) if to.starts_with("->") => (302, "Location", &to[2..], ""),
            (_, Some(code)) if code.starts_with('!') => {
                (code[1..].parse().unwrap(), "Content-Type", "text/html", "")
            }
            (_, Some(body)) => (200, "Content-Type", "text/html", body),
        };
        Ok(Response {
            status,
            headers: vec![(name.into(), value.as_bytes().to_vec())],
            body: body.as_bytes().to_vec(),
            cut: false,
        })
    }
}
impl ExploreTransport for &mut Site {
    fn elapsed(&self) -> Duration {
        self.now
    }
    fn begin_page(&mut self, _: Duration) {}
    fn wait_until(&mut self, t: Duration) -> Result<(), NetError> {
        self.now = t;
        Ok(())
    }
}

const HOME: &str = "<title>Records</title><p>Welcome to the town records.</p>\
    <p><a href=/varnelle>Varnelle</a></p><p><a href=/brask>Brask</a></p>";
const VARNELLE: &str = "<title>Varnelle</title><p>Varnelle was founded in 1432 on the river.</p>";
const BRASK: &str = "<title>Brask</title><p>Brask is a village founded in 1701.</p>";

fn site() -> Site {
    let pages = [("/", HOME), ("/varnelle", VARNELLE), ("/brask", BRASK)];
    Site {
        pages: pages.map(|(path, body)| (path, body.to_owned())).into(),
        ..Site::default()
    }
}

/// A directory of this test alone: never one that was already there.
fn store() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = format!(
        "sourcier-find-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir(&dir).expect("a directory nobody has yet");
    dir
}

struct Ran {
    out: String,
    err: String,
    code: u8,
    why: String,
}

/// The command as typed, against the site; without one, any request panics.
fn find(words: &str, dir: &Path, site: Option<&mut Site>) -> Ran {
    let args = words
        .split('|')
        .map(Into::into)
        .chain(["--store".into(), dir.as_os_str().to_owned()]);
    let Ok(Command::Find(f)) = command(args) else {
        panic!("{words}")
    };
    let (mut out, mut err) = (vec![], vec![]);
    let result = match site {
        Some(site) => super::run(*f, |_| site, &mut out, &mut err),
        None => {
            let none = |_| -> &mut Site { panic!("the network was asked for") };
            super::run(*f, none, &mut out, &mut err)
        }
    };
    let (code, why) = result.map_or_else(|f| (f.0, f.1), |()| (0, String::new()));
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Ran {
        out: text(out),
        err: text(err),
        code,
        why,
    }
}

const READ: &str = "find|founded 1432|--from|https://a.test/|--time|7";
