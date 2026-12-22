use super::{Response, Stop, pattern};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Rules<'a> {
    pub delay: Option<Result<Duration, Stop>>,
    pub maps: Vec<&'a str>,
    // A matching specific group replaces all wildcard groups, even if empty.
    rank: u8,
    current: u8,
    in_rules: bool,
    delay_group: u8,
    after_delay: bool,
    best: Option<(usize, bool)>,
}
impl<'a> Rules<'a> {
    pub fn allowed(&self) -> bool {
        self.best.is_none_or(|(_, allow)| allow)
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
        let token = name
            .split(|c: char| !c.is_ascii_alphabetic() && c != '-' && c != '_')
            .next()
            .unwrap_or_default();
        let rank = if token.eq_ignore_ascii_case("sourcier") {
            2
        } else {
            u8::from(name == "*")
        };
        self.current = self.current.max(rank);
        self.delay_group = self.delay_group.max(rank);
        if rank > self.rank {
            self.rank = rank;
            self.best = None;
            self.delay = None;
        }
    }
    fn line(&mut self, line: &'a str, path: &str) {
        let Some((key, value)) = line.split('#').next().unwrap_or_default().split_once(':') else {
            return;
        };
        let (key, value) = (key.trim(), value.trim());
        if key.eq_ignore_ascii_case("user-agent") {
            self.agent(value);
            return;
        }
        if key.eq_ignore_ascii_case("sitemap") {
            self.maps.push(value);
            return;
        }
        if key.eq_ignore_ascii_case("crawl-delay") {
            self.after_delay = true;
            if self.delay_group != 0 && self.delay_group == self.rank {
                let old = self.delay.unwrap_or(Ok(Duration::ZERO));
                self.delay = Some(old.and_then(|v| delay(value).map(|d| d.max(v))));
            }
            return;
        }
        let allow = key.eq_ignore_ascii_case("allow");
        if !allow && !key.eq_ignore_ascii_case("disallow") {
            return;
        }
        self.in_rules = true;
        self.after_delay = true;
        self.path(value, path, allow);
    }
    fn path(&mut self, value: &str, path: &str, allow: bool) {
        if self.current == 0 || self.current != self.rank || !value.starts_with(['/', '*']) {
            return;
        }
        let (literal, end) = value.strip_suffix('$').map_or((value, ""), |v| (v, "$"));
        let prefix = if value.starts_with('*') { "/" } else { "" };
        let p = prefix.to_owned() + &pattern::normalize(&literal.replace('$', "%24")) + end;
        let candidate = Some((p.len(), allow));
        if candidate > self.best && pattern::matches(&p, path) {
            self.best = candidate
        }
    }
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
pub(super) fn rules<'a>(data: &'a [u8], target: &str) -> Rules<'a> {
    let path = pattern::normalize(&target.replace('*', "%2A").replace('$', "%24"));
    let mut rules = Rules::default();
    for line in data
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(data)
        .split(|b| matches!(b, b'\r' | b'\n'))
    {
        if let Ok(line) = std::str::from_utf8(line) {
            rules.line(line, &path);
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
