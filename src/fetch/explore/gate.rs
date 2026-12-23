use super::*;
use std::collections::{BTreeSet, VecDeque};
use url::Url;
pub(super) fn host(u: &Url) -> &str {
    let h = u.host_str().unwrap_or_default();
    h.strip_suffix('.').unwrap_or(h)
}
pub(super) fn key(u: &Url) -> String {
    let mut normalized = u.clone();
    if u.domain().is_some() && u.host_str() != Some(host(u)) {
        let _ = normalized.set_host(Some(host(u)));
    }
    normalized.into()
}
#[derive(Default)]
struct Pace {
    last: Option<Duration>,
    delay: Duration,
    pages: usize,
}
#[derive(Default)]
pub(super) struct State {
    pub report: Report,
    pub deadline: Duration,
    pub allowed: Option<BTreeSet<String>>,
    pub visited: BTreeSet<String>,
    pub touched: Vec<String>,
    pub retired: Vec<String>,
    pub chain: BTreeSet<String>,
    /// Page addresses of the step in progress, in the order gone through.
    pub hops: Vec<String>,
    pub maps: VecDeque<Url>,
    pub known: BTreeSet<String>,
    pub mapping: bool,
    pub seed: bool,
    pace: BTreeMap<String, Pace>,
}
impl State {
    pub fn check(&self, h: &str) -> Result<(), Restriction> {
        if self.allowed.as_ref().is_some_and(|s| !s.contains(h)) {
            return Err(Restriction::Scope);
        }
        if let Some(&stop) = self.report.stopped.get(h) {
            return Err(Restriction::Stopped(stop));
        }
        Ok(())
    }
    pub fn full(&self, h: &str, o: &ExploreOptions) -> bool {
        self.pace.get(h).is_some_and(|p| p.pages >= o.per_host)
    }
    pub fn candidate(&mut self, raw: &str, l: &FetchLimits) -> Option<Url> {
        let Ok(u) = policy::parse::<()>(raw, None, l.extract.url) else {
            self.report.invalid_url += 1;
            return None;
        };
        match target::port::<()>(l, &u) {
            Ok(_) if u.has_host() => return Some(u),
            Err(Refusal::Scheme) => self.report.scheme += 1,
            Err(Refusal::Port) => self.report.port += 1,
            _ => self.report.invalid_url += 1,
        }
        None
    }
    pub fn add_map(&mut self, raw: &str, o: &ExploreOptions) {
        let Some(m) = o.sitemaps else { return };
        let Some(u) = self.candidate(raw, &o.fetch) else {
            self.report.maps_skipped += 1;
            return;
        };
        if !self.known.contains(&key(&u)) {
            if self.known.len() >= m.files || self.check(host(&u)).is_err() {
                self.report.maps_skipped += 1;
            } else {
                self.known.insert(key(&u));
                self.maps.push_back(u);
            }
        }
    }
}
pub(super) struct Guard<'a>(pub &'a mut State, pub &'a ExploreOptions);
impl<T: ExploreTransport> policy::Gate<T> for Guard<'_> {
    fn visit(&mut self, t: &T, u: &Url, page: bool) -> Result<(), Refusal<T::Error>> {
        let h = host(u);
        let s = &mut self.0;
        if t.elapsed() >= s.deadline {
            return Err(Refusal::Exploration(Restriction::Deadline));
        }
        s.check(h).map_err(Refusal::Exploration)?;
        if page && !s.mapping {
            if !s.visited.insert(key(u)) {
                return Err(Refusal::Exploration(Restriction::Visited));
            }
            s.touched.push(key(u));
            s.hops.push(u.as_str().into());
            if s.chain.insert(h.into()) {
                if s.full(h, self.1) {
                    s.report.host_limit += 1;
                    return Err(Refusal::Exploration(Restriction::HostLimit));
                }
                s.pace.entry(h.into()).or_default().pages += 1;
            }
        }
        Ok(())
    }
    fn rules(&mut self, u: &Url, r: &mut robots::Rules) -> Result<(), Refusal<T::Error>> {
        let h = host(u);
        let s = &mut self.0;
        if let Some(delay) = r.delay {
            match delay.and_then(|d| {
                if d > self.1.ceiling {
                    Err(Stop::OverCeiling)
                } else {
                    Ok(d)
                }
            }) {
                Ok(d) => {
                    let p = s.pace.entry(h.into()).or_default();
                    p.delay = p.delay.max(d);
                }
                Err(why) => {
                    s.retired.push(h.to_owned());
                    s.report.stopped.insert(h.into(), why);
                    return Err(Refusal::Exploration(Restriction::Stopped(why)));
                }
            }
        }
        if s.seed && !s.mapping {
            for raw in std::mem::take(&mut r.maps).lines() {
                s.add_map(raw, self.1)
            }
        }
        Ok(())
    }
    fn send(&mut self, t: &mut T, req: Request) -> Result<Response, Refusal<T::Error>> {
        let h = req.host.strip_suffix('.').unwrap_or(&req.host).to_owned();
        let s = &mut self.0;
        s.check(&h).map_err(Refusal::Exploration)?;
        let p = s.pace.entry(h.clone()).or_default();
        let target = p.last.map_or(Duration::ZERO, |last| {
            last.saturating_add(p.delay.max(self.1.delay))
        });
        if target >= s.deadline || t.elapsed() >= s.deadline {
            s.report.end = End::Time;
            return Err(Refusal::Exploration(Restriction::Deadline));
        }
        if target > t.elapsed() {
            t.wait_until(target).map_err(Refusal::Get)?
        }
        let now = t.elapsed();
        if now >= s.deadline || now < target {
            return Err(Refusal::Exploration(Restriction::Deadline));
        }
        p.last = Some(now);
        let response = t.get(req).map_err(Refusal::Get)?;
        if matches!(response.status, 429 | 503) {
            s.retired.push(h.to_owned());
            s.report.stopped.insert(h, Stop::Status(response.status));
            return Err(Refusal::Status(response.status));
        }
        Ok(response)
    }
}
