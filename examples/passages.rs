use sourcier::{Limits, extract};
use std::env;
use std::error::Error;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

// Allow a few MiB for saved articles and long URLs. Keep terminal excerpts
// short and bound parser costs using the depth and tag sizes tested in Stage 1.
const LIMITS: Limits = Limits {
    page: 4 * 1024 * 1024,
    url: 8192,
    passage: 240,
    depth: 128,
    attributes: 1024,
    links: 10000,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("passages: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let (Some(path), Some(url), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: passages FILE URL".into());
    };
    let url = url.to_str().ok_or("URL must be UTF-8")?;
    let mut html = Vec::new();
    // One extra byte lets extract distinguish overflow from an exact fit.
    File::open(path)?
        .take(LIMITS.page as u64 + 1)
        .read_to_end(&mut html)?;
    print_page(&html, url, io::stdout().lock())
}

fn print_page(html: &[u8], url: &str, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let doc = extract(html, url, seconds.try_into()?, LIMITS)?;
    // Omit retrieved_at so the output stays identical across runs despite the system clock.
    writeln!(out, "title: {}", doc.title)?;
    writeln!(out, "page_sha256: {}", doc.page_sha256)?;
    for p in doc.passages {
        writeln!(out, "{}..{}\t{}", p.start, p.end, p.text)?;
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output() {
        let mut out = Vec::new();
        print_page(
            include_bytes!("../tests/pages/body.html"),
            "opaque",
            &mut out,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            concat!(
                "title: Other\npage_sha256: f827caf36357d3bc82dfaa8e074439661f23b6dcd1ce5f909087553e1a3fc98f\n",
                "0..14\tLoose word now\n15..23\tA & é B\n24..34\tStill here\n"
            )
        );
    }
}
