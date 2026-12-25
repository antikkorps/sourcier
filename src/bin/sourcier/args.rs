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
pub(super) type Options = BTreeMap<String, String>;
pub(super) type Usage<T> = Result<T, String>;

fn option(cmd: &str, key: &str) -> Usage<()> {
    let required = match key {
        "--time" | "--page-bytes" | "--url-bytes" | "--passage-bytes" | "--depth"
        | "--tag-attributes" | "--links" => return Ok(()),
        "--url" | "--kind" => "extract",
        // What reads the network: `find` reads it too, when given `--from`.
        "--redirects" | "--robots-bytes" | "--addresses" | "--header-bytes" | "--allowed"
        | "--timeout-seconds" => match cmd {
            "find" => return Ok(()),
            _ => "fetch",
        },
        "--store" | "--from" | "--from-folder" | "--name" | "--pages" | "--hits" | "--match"
        | "--same-text" | "--labels" | "--budget-seconds" => "find",
        _ => {
            // An unknown option can contain terminal controls or an attached secret.
            let name = key.split('=').next().unwrap_or_default();
            return Err(format!("unknown option {}", name.escape_debug()));
        }
    };
    if required != cmd {
        return Err(format!("{key} is only valid for {required}"));
    }
    Ok(())
}

fn insert_option(
    cmd: &str,
    options: &mut Options,
    arg: OsString,
    args: &mut impl Iterator<Item = OsString>,
) -> Usage<()> {
    let key = arg
        .into_string()
        .map_err(|_| "option names must be UTF-8")?;
    option(cmd, &key)?;
    if options.contains_key(&key) {
        return Err(format!("{key} was given twice"));
    }
    let raw = args
        .next()
        .filter(|v| !v.as_encoded_bytes().starts_with(b"--"))
        .ok_or_else(|| format!("{key} needs a value"))?;
    let value = raw
        .into_string()
        .map_err(|_| format!("{key} needs a UTF-8 value"))?;
    options.insert(key, value);
    Ok(())
}

pub(super) fn collect(
    cmd: &str,
    mut args: impl Iterator<Item = OsString>,
) -> Usage<(OsString, Options)> {
    let mut options = Options::new();
    let mut operand = None;
    let (one, missing) = match cmd {
        "fetch" => ("one URL", "a URL"),
        "find" => ("one query", "a query"),
        _ => ("one file", "a file"),
    };
    let mut literal = false;
    while let Some(arg) = args.next() {
        if !literal && arg == "--" {
            if operand.is_some() {
                return Err("-- must precede the final operand".into());
            }
            literal = true;
            continue;
        }
        if !literal && arg.as_encoded_bytes().starts_with(b"--") {
            insert_option(cmd, &mut options, arg, &mut args)?;
        } else if operand.replace(arg).is_some() {
            return Err(format!("{cmd} accepts only {one}"));
        }
    }
    let operand = operand
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{cmd} requires {missing}"))?;
    Ok((operand, options))
}

pub(super) fn number(opts: &mut Options, key: &str, default: usize, min: usize) -> Usage<usize> {
    let Some(raw) = opts.remove(key) else {
        return Ok(default);
    };
    raw.parse()
        .ok()
        .filter(|n| *n >= min && raw.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| format!("{key} must be an integer from {min} to {}", usize::MAX))
}

fn pair(s: &str) -> Option<(String, u16)> {
    let (scheme, port) = s.split_once(':')?;
    if !matches!(scheme, "http" | "https") || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let port = port.parse().ok()?;
    (port != 0).then(|| (scheme.into(), port))
}

pub(super) fn network(opts: &mut Options, l: &mut FetchLimits) -> Usage<Duration> {
    l.redirects = number(opts, "--redirects", l.redirects, 0)?;
    l.robots = number(opts, "--robots-bytes", l.robots, 512000)?;
    l.addresses = number(opts, "--addresses", l.addresses, 1)?;
    l.headers = number(opts, "--header-bytes", l.headers, 1)?;
    if let Some(list) = opts.remove("--allowed") {
        let message = "--allowed needs comma-separated http or https pairs with ports from 1 to 65535 (for example https:443)";
        l.allowed = list
            .split(',')
            .map(pair)
            .collect::<Option<_>>()
            .ok_or(message)?;
    }
    Ok(Duration::from_secs(
        number(opts, "--timeout-seconds", 15, 1)? as u64,
    ))
}

pub(super) fn limits(o: &mut Options) -> Usage<Limits> {
    Ok(Limits {
        page: number(o, "--page-bytes", 4194304, 1)?,
        url: number(o, "--url-bytes", 8192, 1)?,
        passage: number(o, "--passage-bytes", 240, 4)?,
        depth: number(o, "--depth", 128, 1)?,
        links: number(o, "--links", 10000, 1)?,
        attributes: number(o, "--tag-attributes", 256, 1)?,
    })
}

pub fn parse(mut args: impl Iterator<Item = OsString>) -> Usage<Args> {
    let command = args.next();
    let cmd = match command.as_deref().and_then(|v| v.to_str()) {
        Some(cmd @ ("extract" | "fetch")) => cmd,
        _ => return Err("expected the command fetch, extract or find".into()),
    };
    let (operand, mut o) = collect(cmd, args)?;
    let bounds = limits(&mut o)?;
    let time = time(&mut o)?;
    if cmd == "extract" {
        return local(operand, &mut o, time, bounds);
    }
    let mut limits = FetchLimits::new(bounds, 5);
    let timeout = network(&mut o, &mut limits)?;
    Ok(Args::Fetch {
        url: operand
            .into_string()
            .map_err(|_| "fetch requires a UTF-8 URL")?,
        time,
        limits,
        timeout,
    })
}

pub(super) fn time(o: &mut Options) -> Usage<Option<i64>> {
    let (min, max) = (i64::MIN, i64::MAX);
    o.remove("--time")
        .map(|t| t.parse())
        .transpose()
        .map_err(|_| format!("--time must be an integer from {min} to {max}"))
}

fn local(operand: OsString, o: &mut Options, time: Option<i64>, bounds: Limits) -> Usage<Args> {
    let kind = match o.remove("--kind").as_deref() {
        None | Some("html") => PageKind::Html,
        Some("text") => PageKind::Text,
        _ => return Err("--kind must be html or text".into()),
    };
    let url = o.remove("--url").ok_or("extract requires --url")?;
    if url.is_empty() {
        return Err("--url must be nonempty".into());
    }
    Ok(Args::Extract {
        path: operand.into(),
        url,
        kind,
        time: time.ok_or("extract requires --time")?,
        limits: bounds,
    })
}
