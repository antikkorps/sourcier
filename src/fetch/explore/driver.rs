use super::queue::Queue;
use super::{gate::*, *};
use std::collections::BTreeSet;
use url::Host;
/// One run sharing a monotonic deadline and host pacing across fresh fetches.
pub struct Explorer<'a, T: ExploreTransport> {
    pub(super) t: &'a mut T,
    pub(super) o: ExploreOptions,
    pub(super) s: State,
    time: i64,
    pub(super) queue: Queue,
    pub(super) files: robots::Files,
    hashes: BTreeMap<String, String>,
}
impl ExploreOptions {
    fn hosts(&self) -> Result<Option<BTreeSet<String>>, ExtractError> {
        Ok(match &self.scope {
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
            Scope::Seeds => Some(BTreeSet::new()),
        })
    }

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
    /// Validate options and admit seeds without performing I/O.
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
        s.allowed = o.hosts()?;
        let mut x = Self {
            t,
            o,
            s,
            time,
            queue: Queue::default(),
            files: robots::Files::new(),
            hashes: BTreeMap::new(),
        };
        for raw in seeds {
            x.enqueue(raw, 0);
        }
        Ok(x)
    }
    pub(super) fn expired(&self) -> bool {
        self.t.elapsed() >= self.s.deadline || self.s.report.end == End::Time
    }
    /// Attempt a pending ID. Returns None for stale IDs or a spent budget.
    pub fn step(&mut self, id: usize) -> Option<Event<T::Error>> {
        if self.expired() || self.s.report.attempts >= self.o.pages {
            return None;
        }
        let c = self.queue.take(id)?;
        self.s.seed = c.depth == 0;
        self.s.chain.clear();
        self.s.report.attempts += 1;
        self.t.begin_page(self.s.deadline);
        let result = self.read(&c);
        self.prune();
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
        self.prune();
        Some(event)
    }
    fn read(&mut self, c: &Candidate) -> Result<Document, FetchError<T::Error>> {
        if c.overlong {
            return Err(policy::fail(
                "<input>",
                Refusal::Extract(ExtractError::UrlTooLong),
            ));
        }
        let raw = &c.url;
        let l = &self.o.fetch;
        let u = policy::parse(raw, None, l.extract.url)?;
        let (u, r, chain) = policy::read(
            u,
            l,
            self.t,
            &mut Guard(&mut self.s, &self.o),
            &mut self.files,
            None,
        )?;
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
    /// Stop now and return counts including pending work.
    pub fn finish(mut self) -> Report {
        self.s.report.pending = self.queue.items.len();
        self.s.report.end = if self.expired() {
            End::Time
        } else if self.queue.items.is_empty() {
            End::Exhausted
        } else if self.s.report.attempts >= self.o.pages {
            End::Pages
        } else {
            End::Caller
        };
        self.s.report
    }
}
/// Stream breadth-first events with the same limits and clock as [Explorer].
pub fn explore<T: ExploreTransport>(
    seeds: &[&str],
    time: i64,
    o: ExploreOptions,
    t: &mut T,
    mut emit: impl FnMut(Event<T::Error>),
) -> Result<Report, ExtractError> {
    let mut x = Explorer::new(seeds, time, o, t)?;
    while let Some(&id) = x.queue.items.keys().next() {
        let Some(e) = x.step(id) else { break };
        emit(e)
    }
    Ok(x.finish())
}
