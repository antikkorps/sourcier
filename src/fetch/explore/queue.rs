use super::{gate::*, *};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Queue {
    next: usize,
    pub items: BTreeMap<usize, Candidate>,
    ids: BTreeMap<String, usize>,
    by_host: BTreeMap<String, BTreeSet<usize>>,
}
impl Queue {
    pub fn take(&mut self, id: usize) -> Option<Candidate> {
        let c = self.items.remove(&id)?;
        self.ids.remove(&c.key);
        if let Some(ids) = self.by_host.get_mut(&c.host) {
            ids.remove(&id);
            if ids.is_empty() {
                self.by_host.remove(&c.host);
            }
        }
        Some(c)
    }
    fn remove_host(&mut self, h: &str) -> usize {
        let ids = self.by_host.remove(h).unwrap_or_default();
        let count = ids.len();
        for id in ids {
            self.take(id);
        }
        count
    }
}
impl<T: ExploreTransport> Explorer<'_, T> {
    pub(super) fn prune(&mut self) {
        for k in self.s.touched.drain(..) {
            if let Some(&id) = self.queue.ids.get(&k) {
                self.queue.take(id);
            }
        }
        for h in self.s.retired.drain(..) {
            self.s.report.excluded += self.queue.remove_host(&h);
        }
        for h in &self.s.chain {
            if self.s.full(h, &self.o) {
                self.s.report.host_limit += self.queue.remove_host(h);
            }
        }
    }
    pub(super) fn enqueue(&mut self, raw: &str, depth: usize) {
        let parsed = policy::parse::<()>(raw, None, self.o.fetch.extract.url);
        let (k, h, url) = match parsed {
            Ok(u) => (key(&u), host(&u).to_string(), String::from(u)),
            Err(_) if depth > 0 => {
                self.s.report.excluded += 1;
                return;
            }
            Err(_) => {
                let raw = if raw.len() > self.o.fetch.extract.url {
                    ""
                } else {
                    raw
                };
                (raw.into(), String::new(), raw.into())
            }
        };
        if self.queue.ids.contains_key(&k) || self.s.visited.contains(&k) {
            return;
        }
        if !self.admit(&h, depth) {
            return;
        }
        self.insert(k, h, url, depth, raw.len() > self.o.fetch.extract.url);
    }
    fn insert(&mut self, k: String, h: String, url: String, depth: usize, overlong: bool) {
        let q = &mut self.queue;
        let id = q.next;
        q.next += 1;
        q.ids.insert(k.clone(), id);
        q.by_host.entry(h.clone()).or_default().insert(id);
        q.items.insert(
            id,
            Candidate {
                id,
                url,
                depth,
                key: k,
                host: h,
                overlong,
            },
        );
    }
    fn admit(&mut self, h: &str, depth: usize) -> bool {
        if depth > 0 && self.s.check(h).is_err() {
            self.s.report.excluded += 1
        } else if self.s.full(h, &self.o) {
            self.s.report.host_limit += 1
        } else if depth > self.o.depth {
            self.s.report.too_deep += 1
        } else if self.queue.items.len() >= self.o.pending {
            self.s.report.overflow += 1
        } else {
            if depth == 0
                && matches!(self.o.scope, Scope::Seeds)
                && let Some(set) = &mut self.s.allowed
            {
                set.insert(h.into());
            }
            return true;
        }
        false
    }
    /// Admitted candidates in discovery order.
    pub fn pending(&self) -> impl Iterator<Item = &Candidate> {
        self.queue.items.values()
    }
    /// Free a pending slot. A later discovery can offer the URL again.
    pub fn discard(&mut self, id: usize) -> bool {
        let found = self.queue.take(id).is_some();
        self.s.report.discarded += usize::from(found);
        found
    }
}
