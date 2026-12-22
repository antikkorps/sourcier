use super::{Response, pattern};

#[derive(Default)]
struct Rules {
    // A matching specific group replaces all wildcard groups, even if empty.
    rank: u8,
    current: u8,
    in_rules: bool,
    best: Option<(usize, bool)>,
}
impl Rules {
    fn agent(&mut self, name: &str) {
        if self.in_rules {
            self.current = 0;
            self.in_rules = false;
        }
        let rank = if name.eq_ignore_ascii_case("sourcier") {
            2
        } else {
            u8::from(name == "*")
        };
        self.current = self.current.max(rank);
        if rank > self.rank {
            self.rank = rank;
            self.best = None;
        }
    }
    fn line(&mut self, line: &str, path: &str) {
        let Some((key, value)) = line.split('#').next().unwrap_or_default().split_once(':') else {
            return;
        };
        let (key, value) = (key.trim(), value.trim());
        if key.eq_ignore_ascii_case("user-agent") {
            self.agent(value);
            return;
        }
        let allow = key.eq_ignore_ascii_case("allow");
        if !allow && !key.eq_ignore_ascii_case("disallow") {
            return;
        }
        self.in_rules = true;
        if self.current == 0 || self.current != self.rank || !value.starts_with('/') {
            return;
        }
        let (literal, end) = value.strip_suffix('$').map_or((value, ""), |v| (v, "$"));
        let p = pattern::normalize(&literal.replace('$', "%24")) + end;
        let candidate = Some((p.len(), allow));
        if candidate > self.best && pattern::matches(&p, path) {
            self.best = candidate
        }
    }
}
pub(super) fn allowed(r: &Response, cap: usize, target: &str) -> bool {
    let mut data = &r.body[..cap.min(r.body.len())];
    if r.cut || r.body.len() > cap {
        let end = data
            .iter()
            .rposition(|b| matches!(b, b'\r' | b'\n'))
            .map_or(0, |i| i + 1);
        data = &data[..end];
    }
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
    rules.best.is_none_or(|(_, allow)| allow)
}
