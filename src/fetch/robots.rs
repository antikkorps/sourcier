mod agents;
use super::Refusal;
use super::{Response, Stop, pattern};
use agents::{AGENTS, Groups, LEGACY, OURS};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Rules {
    pub delay: Option<Result<Duration, Stop>>,
    pub maps: String,
    // A matching specific group replaces all wildcard groups, even if empty.
    rank: u8,
    current: u8,
    in_rules: bool,
    delay_group: u8,
    after_delay: bool,
    groups: Groups,
    // Store unexpanded values so escaping cannot inflate the cache.
    paths: Vec<(u32, bool, Box<str>)>,
}
impl Rules {
    pub fn check<E>(&self, target: &str) -> Result<bool, Refusal<E>> {
        let active = if self.rank == 2 { OURS } else { OURS - 1 };
        let best = self.winners(target, active);
        if !best[AGENTS.len()].1 || !best[0].1 || !best[AGENTS.len() - 1].1 {
            return Err(Refusal::Disallowed);
        }
        if let Some(i) = best.iter().position(|&(_, allow)| !allow) {
            return Err(Refusal::AiRefused {
                group: AGENTS[i],
                signal: false,
            });
        }
        if let Some(group) = self.groups.refusal(active) {
            return Err(Refusal::AiRefused {
                group,
                signal: true,
            });
        }
        Ok(self.groups.no_index(active))
    }
    fn winners(&self, target: &str, active: u32) -> [(usize, bool); AGENTS.len() + 1] {
        let path = pattern::normalize(&target.replace('*', "%2A").replace('$', "%24"));
        let mut best = [(0, true); AGENTS.len() + 1];
        for &(members, allow, ref value) in &self.paths {
            let mut bits = members & (active | LEGACY);
            if bits == 0 {
                continue;
            }
            let p = normalize_rule(value);
            if pattern::matches(&p, &path) {
                while bits != 0 {
                    let slot = &mut best[bits.trailing_zeros() as usize];
                    *slot = (*slot).max((p.len(), allow));
                    bits &= bits - 1;
                }
            }
        }
        best
    }
    fn agent(&mut self, name: &str) {
        if self.in_rules {
            self.current = 0;
            self.in_rules = false;
        }
        // RFC 9309 extension lines must never end the group for path rules.
        if self.after_delay {
            self.delay_group = 0;
            self.after_delay = false;
        }
        let bit = agents::mask(name);
        self.groups.agent(bit);
        let rank = match bit {
            OURS => 2,
            1 => 1,
            _ => 0,
        };
        self.current = self.current.max(rank);
        self.delay_group = self.delay_group.max(rank);
        if rank > self.rank {
            self.rank = rank;
            if rank == 2 {
                self.paths.clear();
            }
            self.delay = None;
        }
    }
    fn line(&mut self, line: &str) {
        let Some((key, value)) = line.split('#').next().unwrap_or_default().split_once(':') else {
            return;
        };
        let (key, value) = (key.trim(), value.trim());
        if key.eq_ignore_ascii_case("user-agent") {
            self.agent(value);
            return;
        }
        if key.eq_ignore_ascii_case("content-signal") {
            self.groups.signal(value);
            return;
        }
        if key.eq_ignore_ascii_case("sitemap") {
            self.maps.push_str(value);
            self.maps.push('\n');
            return;
        }
        if key.eq_ignore_ascii_case("crawl-delay") {
            self.record_delay(value);
            return;
        }
        let allow = key.eq_ignore_ascii_case("allow");
        if allow || key.eq_ignore_ascii_case("disallow") {
            self.path(value, allow);
        }
    }
    fn record_delay(&mut self, value: &str) {
        self.after_delay = true;
        if self.delay_group != 0 && self.delay_group == self.rank {
            let old = self.delay.unwrap_or(Ok(Duration::ZERO));
            self.delay = Some(old.and_then(|v| delay(value).map(|d| d.max(v))));
        }
    }
    fn path(&mut self, value: &str, allow: bool) {
        self.in_rules = true;
        self.after_delay = true;

        self.groups.rule();
        // Content-Signal ends a group for the new rules. Also keep the original
        // stage 2a winner so that splitting a group cannot lift a denial.
        let mut members = self.groups.current;
        if self.current != 0 && self.current == self.rank {
            members |= LEGACY;
        }
        if members != 0 && value.starts_with(['/', '*']) {
            self.paths.push((members, allow, value.into()));
        }
    }
}
fn normalize_rule(value: &str) -> String {
    let (literal, end) = value.strip_suffix('$').map_or((value, ""), |v| (v, "$"));
    let prefix = if value.starts_with('*') { "/" } else { "" };
    prefix.to_owned() + &pattern::normalize(&literal.replace('$', "%24")) + end
}
pub(super) fn complete_lines(r: &Response, cap: usize) -> &[u8] {
    let mut data = &r.body[..cap.min(r.body.len())];
    if r.cut || r.body.len() > cap {
        let end = data
            .iter()
            .rposition(|b| matches!(b, b'\r' | b'\n'))
            .map_or(0, |i| i + 1);
        data = &data[..end];
    }
    data
}
pub(super) type Files = std::collections::BTreeMap<String, Option<Rules>>;

pub(super) fn rules(data: &[u8]) -> Rules {
    let mut rules = Rules::default();
    for line in data
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(data)
        .split(|b| matches!(b, b'\r' | b'\n'))
    {
        if let Ok(line) = std::str::from_utf8(line) {
            rules.line(line);
        }
    }
    rules
}

fn delay(value: &str) -> Result<Duration, Stop> {
    let (whole, frac) = value.split_once('.').map_or((value, ""), |(a, b)| (a, b));
    if whole.is_empty()
        || value.ends_with('.')
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(Stop::Malformed);
    }
    let secs = whole.parse().map_err(|_| Stop::Overflow)?;
    let mut ms = 0;
    for (digit, weight) in frac.bytes().zip([100, 10, 1]) {
        ms += u64::from(digit - b'0') * weight
    }
    if frac.bytes().skip(3).any(|b| b != b'0') {
        ms += 1
    }
    Duration::from_secs(secs)
        .checked_add(Duration::from_millis(ms))
        .ok_or(Stop::Overflow)
}
