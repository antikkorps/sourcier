use sourcier::{FetchLimits, Limits, PageKind};
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, time::Duration};

pub enum Args {
    Extract {
        path: PathBuf,
        url: String,
        kind: PageKind,
        time: i64,
        limits: Limits,
    },
    Fetch {
        url: String,
        time: Option<i64>,
        limits: FetchLimits,
        timeout: Duration,
    },
}
type Options = BTreeMap<String, String>;
fn collect(mut args: impl Iterator<Item = OsString>) -> Option<(OsString, Options)> {
    let mut options = Options::new();
    let mut operand = None;
    while let Some(arg) = args.next() {
        if arg == "--" {
            if operand.is_some() {
                return None;
            }
            operand = args.next();
            if args.next().is_some() {
                return None;
            }
            break;
        }
        if arg.as_encoded_bytes().starts_with(b"--") {
            let key = arg.into_string().ok()?;
            let value = args.next()?.into_string().ok()?;
            if value.starts_with("--") || options.insert(key, value).is_some() {
                return None;
            }
        } else if operand.replace(arg).is_some() {
            return None;
        }
    }
    Some((operand?, options))
}

fn number(opts: &mut Options, key: &str, default: usize, min: usize) -> Option<usize> {
    let Some(raw) = opts.remove(key) else {
        return Some(default);
    };
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = raw.parse().ok()?;
    (n >= min).then_some(n)
}

fn pair(s: &str) -> Option<(String, u16)> {
    let (scheme, port) = s.split_once(':')?;
    if !matches!(scheme, "http" | "https") || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let port = port.parse().ok()?;
    (port != 0).then(|| (scheme.into(), port))
}

fn network(opts: &mut Options, l: &mut FetchLimits) -> Option<Duration> {
    l.redirects = number(opts, "--redirects", l.redirects, 0)?;
    l.robots = number(opts, "--robots-bytes", l.robots, 512000)?;
    l.addresses = number(opts, "--addresses", l.addresses, 1)?;
    l.headers = number(opts, "--header-bytes", l.headers, 1)?;
    if let Some(list) = opts.remove("--allowed") {
        l.allowed = list.split(',').map(pair).collect::<Option<_>>()?;
    }
    Some(Duration::from_secs(
        number(opts, "--timeout-seconds", 15, 1)? as u64,
    ))
}

fn limits(o: &mut Options) -> Option<Limits> {
    Some(Limits {
        page: number(o, "--page-bytes", 4194304, 1)?,
        url: number(o, "--url-bytes", 8192, 1)?,
        passage: number(o, "--passage-bytes", 240, 4)?,
        depth: number(o, "--depth", 128, 1)?,
        tag: number(o, "--tag-bytes", 16384, 1)?,
    })
}

pub fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Args> {
    let cmd = args.next()?;
    let (operand, mut o) = collect(args)?;
    let bounds = limits(&mut o)?;
    let time = match o.remove("--time") {
        Some(t) => Some(t.parse().ok()?),
        None => None,
    };
    let parsed = if cmd == "extract" {
        local(operand, &mut o, time?, bounds)?
    } else if cmd == "fetch" && !operand.is_empty() {
        let mut limits = FetchLimits::new(bounds, 5);
        let timeout = network(&mut o, &mut limits)?;
        Args::Fetch {
            url: operand.into_string().ok()?,
            time,
            limits,
            timeout,
        }
    } else {
        return None;
    };
    o.is_empty().then_some(parsed)
}

fn local(operand: OsString, o: &mut Options, time: i64, bounds: Limits) -> Option<Args> {
    let kind = match o.remove("--kind").as_deref() {
        None | Some("html") => PageKind::Html,
        Some("text") => PageKind::Text,
        _ => return None,
    };
    let url = o.remove("--url").filter(|s| !s.is_empty())?;
    Some(Args::Extract {
        path: operand.into(),
        url,
        kind,
        time,
        limits: bounds,
    })
}
