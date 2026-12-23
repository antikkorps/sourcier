mod args;
mod find;
mod output;
#[cfg(test)]
mod tests;
use args::Args;
use sourcier::{
    Document, ExtractError, FetchError, NetError, NetTransport, Refusal, Transport,
    extract_with_kind,
};
use std::{
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug)]
struct Failure(u8, String);
impl From<ExtractError> for Failure {
    fn from(e: ExtractError) -> Self {
        let code = match e {
            ExtractError::InvalidLimits | ExtractError::EmptyUrl => 2,
            _ => 3,
        };
        Self(code, e.to_string())
    }
}

fn classify(reason: &Refusal<NetError>) -> u8 {
    use Refusal::*;
    match reason {
        InvalidUrl => 2,
        Extract(ExtractError::InvalidLimits | ExtractError::EmptyUrl) => 2,
        Robots(e) => classify(&e.reason),
        Empty => 4,
        Resolve(NetError::HeadersTooLarge | NetError::InvalidRequest)
        | Get(NetError::HeadersTooLarge | NetError::InvalidRequest) => 3,
        Resolve(_) | Get(_) => 4,
        _ => 3,
    }
}

impl From<FetchError<NetError>> for Failure {
    fn from(mut e: FetchError<NetError>) -> Self {
        // Keep untrusted URLs, including query strings, out of diagnostics.
        let code = classify(&e.reason);
        let mut context = "";
        while let Refusal::Robots(inner) = e.reason {
            context = " while fetching robots.txt";
            e = *inner;
        }
        let mut message = match &e.reason {
            Refusal::Resolve(err) | Refusal::Get(err) => {
                let mut text = err.to_string();
                if let Some(initial) = text.get_mut(..1) {
                    initial.make_ascii_lowercase();
                }
                text.trim_end_matches('.').to_owned()
            }
            _ => {
                e.url = match e.reason {
                    Refusal::AiRefused { .. } => "the site's robots.txt",
                    _ => "the request",
                }
                .into();
                e.to_string()
            }
        };
        message.push_str(context);
        Self(code, message)
    }
}

fn timestamp() -> Result<i64, Failure> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| d.as_secs().try_into().ok())
        .ok_or_else(|| Failure(1, "cannot read the system time".into()))
}

fn read(path: &std::path::Path, limit: usize) -> Result<Vec<u8>, Failure> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| {
            f.take((limit as u64).saturating_add(1))
                .read_to_end(&mut bytes)
        })
        .map_err(|e| Failure(1, format!("cannot read the input file ({e})")))?;
    Ok(bytes)
}

fn document<T: Transport<Error = NetError>>(
    a: Args,
    transport: impl FnOnce(std::time::Duration) -> T,
) -> Result<(Document, Vec<String>), Failure> {
    match a {
        Args::Extract {
            path,
            url,
            kind,
            time,
            limits,
        } => {
            let bytes = read(&path, limits.page)?;
            let d = extract_with_kind(&bytes, &url, time, limits, kind, None)?;
            Ok((d, vec![url]))
        }
        Args::Fetch {
            url,
            time,
            limits,
            timeout,
        } => remote(&url, time, limits, &mut transport(timeout)),
    }
}

fn remote(
    url: &str,
    time: Option<i64>,
    limits: sourcier::FetchLimits,
    t: &mut impl Transport<Error = NetError>,
) -> Result<(Document, Vec<String>), Failure> {
    let time = match time {
        Some(n) => n,
        None => timestamp()?,
    };
    let p = sourcier::fetch(url, time, &limits, t)?;
    let d = p.extract(limits.extract)?;
    Ok((d, p.chain))
}

/// A reader that went away is not worth a sentence.
fn written(e: io::Error) -> Failure {
    if e.kind() == io::ErrorKind::BrokenPipe {
        Failure(1, String::new())
    } else {
        Failure(1, "cannot write the output".into())
    }
}

fn run() -> Result<(), Failure> {
    let args = std::env::args_os().skip(1);
    let command = find::args::command(args).map_err(|msg| Failure(2, msg))?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut err = io::stderr().lock();
    match command {
        find::args::Command::Find(f) => find::run(*f, NetTransport::new, &mut out, &mut err),
        find::args::Command::Page(args) => {
            let (doc, chain) = document(args, NetTransport::new)?;
            output::emit(&mut out, &mut err, &doc, &chain).map_err(written)
        }
    }
}

impl Failure {
    fn report(self, err: &mut impl Write) -> ExitCode {
        if !self.1.is_empty() {
            let _ = writeln!(err, "sourcier: {}.", self.1);
        }
        ExitCode::from(self.0)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => failure.report(&mut io::stderr().lock()),
    }
}
