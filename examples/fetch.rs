use sourcier::{FetchLimits, Limits, NetTransport, fetch_and_extract};
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fetch: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(url), None) = (args.next(), args.next()) else {
        return Err("usage: fetch URL".into());
    };
    let limits = Limits {
        page: 4 * 1024 * 1024,
        url: 8192,
        passage: 240,
        depth: 128,
        attributes: 4096,
        links: 10000,
    };
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut net = NetTransport::new(Duration::from_secs(15));
    let doc = fetch_and_extract(
        &url,
        seconds.try_into()?,
        &FetchLimits::new(limits, 5),
        &mut net,
    )?;
    let mut out = io::stdout().lock();
    for passage in doc.passages {
        writeln!(
            out,
            "{}..{}\t{}",
            passage.start,
            passage.end,
            passage.text.escape_debug()
        )?;
    }
    Ok(())
}
