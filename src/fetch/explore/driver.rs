use super::{gate::*, *};
use std::collections::BTreeSet;
use url::{Host, Url};
pub struct Explorer<'a, T: ExploreTransport> {
    pub(super) t: &'a mut T,
    pub(super) o: ExploreOptions,
    pub(super) s: State,
    time: i64,
    next: usize,
    queue: BTreeMap<usize, Candidate>,
    ids: BTreeMap<String, usize>,
    hashes: BTreeMap<String, String>,
}
impl ExploreOptions {
    fn validate(&self) -> Result<(), ExtractError> {
        if self.pages == 0
            || self.pending < self.pages
            || self.per_host == 0
            || self.budget.is_zero()
            || self.delay > self.ceiling
            || self
                .sitemaps
                .is_some_and(|m| m.files == 0 || m.entries == 0 || m.bytes == 0)
        {
            return Err(ExtractError::InvalidLimits);
        }
        policy::valid(&self.fetch)
    }
}
impl<'a, T: ExploreTransport> Explorer<'a, T> {
    pub fn new(
        seeds: &[&str],
        time: i64,
        o: ExploreOptions,
        t: &'a mut T,
    ) -> Result<Self, ExtractError> {
        o.validate()?;
        let mut s = State::default();
        s.deadline = t
            .elapsed()
            .checked_add(o.budget)
            .ok_or(ExtractError::InvalidLimits)?;
        s.allowed = match &o.scope {
            Scope::Anywhere => None,
            Scope::Hosts(names) => {
                let mut set = BTreeSet::new();
                for name in names {
                    let h = Host::parse(name)
                        .map_err(|_| ExtractError::InvalidLimits)?
                        .to_string();
                    set.insert(h.strip_suffix('.').unwrap_or(&h).to_string());
                }
                Some(set)
            }
            Scope::Seeds => Some(
                seeds
                    .iter()
                    .take(o.pending)
                    .filter_map(|raw| policy::parse::<()>(raw, None, o.fetch.extract.url).ok())
                    .map(|u| host(&u).into())
                    .collect(),
            ),
        };
        let mut x = Self {
            t,
            o,
            s,
            time,
            next: 0,
            queue: BTreeMap::new(),
            ids: BTreeMap::new(),
            hashes: BTreeMap::new(),
        };
        for raw in seeds {
            x.enqueue(raw, 0);
        }
        Ok(x)
    }
    pub(super) fn enqueue(&mut self, raw: &str, depth: usize) {
        let parsed = policy::parse::<()>(raw, None, self.o.fetch.extract.url);
        let (k, url) = match parsed {
            Ok(u) => {
                let h = host(&u);
                if depth > 0 && self.s.check(h).is_err() {
                    self.s.report.excluded += 1;
                    return;
                }
                if self.s.full(h, &self.o) {
                    self.s.report.host_limit += 1;
                    return;
                }
                (key(&u), String::from(u))
            }
            Err(_) => {
                if depth > 0 {
                    self.s.report.excluded += 1;
                    return;
                }
                let raw = if raw.len() > self.o.fetch.extract.url {
                    ""
                } else {
                    raw
                };
                (raw.to_string(), raw.to_string())
            }
        };
        if self.ids.contains_key(&k) || self.s.visited.contains(&k) {
            return;
        }
        if depth > self.o.depth {
            self.s.report.too_deep += 1;
            return;
        }
        if self.queue.len() >= self.o.pending {
            self.s.report.overflow += 1;
            return;
        }
        let id = self.next;
        self.next += 1;
        self.ids.insert(k, id);
        self.queue.insert(id, Candidate { id, url, depth });
    }
    pub fn pending(&self) -> impl Iterator<Item = &Candidate> {
        self.queue.values()
    }
    fn take(&mut self, id: usize) -> Option<Candidate> {
        let c = self.queue.remove(&id)?;
        let k = Url::parse(&c.url)
            .map(|u| key(&u))
            .unwrap_or_else(|_| c.url.clone());
        self.ids.remove(&k);
        Some(c)
    }
    pub fn discard(&mut self, id: usize) -> bool {
        let found = self.take(id).is_some();
        self.s.report.discarded += usize::from(found);
        found
    }
    pub(super) fn expired(&self) -> bool {
        self.t.elapsed() >= self.s.deadline || self.s.report.end == End::Time
    }
    pub fn step(&mut self, id: usize) -> Option<Event<T::Error>> {
        if self.expired() || self.s.report.attempts >= self.o.pages {
            return None;
        }
        let c = self.take(id)?;
        self.s.seed = c.depth == 0;
        self.s.chain.clear();
        self.s.report.attempts += 1;
        self.t.begin_page(self.s.deadline);
        let result = self.read(&c.url);
        for k in self.s.touched.drain(..) {
            if let Some(other) = self.ids.remove(&k) {
                self.queue.remove(&other);
            }
        }
        if self.expired() {
            return None;
        }
        let event = match result {
            Ok(d) => self.accept(d, c.depth + 1),
            Err(e) => {
                self.s.report.failures += 1;
                Event::Failure(e)
            }
        };
        self.sitemaps();
        Some(event)
    }
    fn read(&mut self, raw: &str) -> Result<Document, FetchError<T::Error>> {
        let l = &self.o.fetch;
        let u = policy::parse(raw, None, l.extract.url)?;
        let (u, r, chain) = policy::read(u, l, self.t, &mut Guard(&mut self.s, &self.o), None)?;
        let p = policy::page(u, r, chain, self.time, l)?;
        crate::extract_with_kind(
            &p.bytes,
            &p.url,
            self.time,
            l.extract,
            p.kind,
            p.charset.as_deref(),
        )
        .map_err(|e| policy::fail(&p.url, Refusal::Extract(e)))
    }
    fn accept(&mut self, d: Document, depth: usize) -> Event<T::Error> {
        for link in &d.links {
            if !link.nofollow || self.o.follow_marked {
                self.enqueue(&link.url, depth)
            }
        }
        if let Some(first) = self.hashes.get(&d.page_sha256) {
            self.s.report.duplicates += 1;
            Event::Duplicate {
                url: d.url,
                first: first.clone(),
            }
        } else {
            self.hashes.insert(d.page_sha256.clone(), d.url.clone());
            self.s.report.documents += 1;
            Event::Page(d)
        }
    }
    fn sitemaps(&mut self) {}
    pub fn finish(mut self) -> Report {
        self.s.report.pending = self.queue.len();
        self.s.report.end = if self.expired() {
            End::Time
        } else if self.queue.is_empty() {
            End::Exhausted
        } else if self.s.report.attempts >= self.o.pages {
            End::Pages
        } else {
            End::Caller
        };
        self.s.report
    }
}
pub fn explore<T: ExploreTransport>(
    seeds: &[&str],
    time: i64,
    o: ExploreOptions,
    t: &mut T,
    mut emit: impl FnMut(Event<T::Error>),
) -> Result<Report, ExtractError> {
    let mut x = Explorer::new(seeds, time, o, t)?;
    while let Some(&id) = x.queue.keys().next() {
        let Some(e) = x.step(id) else { break };
        emit(e)
    }
    Ok(x.finish())
}
