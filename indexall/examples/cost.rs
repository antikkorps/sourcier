//! Synthetic store cost harness. Build once, then run the release binary:
//! `cost prepare CORPUS SIZE DIR`, `cost open DIR`, and
//! `cost query DIR QUERY any|all passage|text`, and
//! `cost series DIR REPEATS SPEC...`, where SPEC is `NAME|QUERY|MODE|EACH`.
//! CORPUS is `ordinary` or `dense`. The Python driver in `measures/cost`
//! separates preparation from open/query and records per-process peak RSS.
//! Not a test.
use indexall::{Each, Limits, Match, Page, Passage, Scan, Settings, Writer};
use std::error::Error;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy)]
enum Corpus {
    Ordinary,
    Dense,
}

impl Corpus {
    fn parse(text: &str) -> Result<Self, Box<dyn Error>> {
        match text {
            "ordinary" => Ok(Self::Ordinary),
            "dense" => Ok(Self::Dense),
            _ => Err(format!("unknown corpus {text}").into()),
        }
    }

    fn page(self, i: usize) -> Page {
        match self {
            Self::Ordinary => ordinary_page(i),
            Self::Dense => dense_page(i),
        }
    }
}

fn passage(text: String) -> Passage {
    let end = text.len() as u64;
    Passage {
        text,
        start: 0,
        end,
        preformatted: false,
    }
}

fn page(url: String, text: String) -> Page {
    Page {
        url,
        title: String::new(),
        retrieved_at: 0,
        page_sha256: "0".repeat(64),
        passages: vec![passage(text)],
    }
}

fn ordinary_page(i: usize) -> Page {
    // 23 words normally, and 24 when `sun` is present.
    let mut text = String::from(if i.is_multiple_of(10) {
        "the sun "
    } else {
        "the "
    });
    for j in 0..22 {
        text.push_str(&format!("w{} ", (i * 31 + j * 17) % 5000));
    }
    page(format!("https://example.invalid/{i}"), text)
}

fn dense_page(i: usize) -> Page {
    let mut text = (0..32).map(|j| format!("w{j} ")).collect::<String>();
    text.push_str(&format!("x{}", i % 7));
    page(format!("https://example.invalid/{i}"), text)
}

fn limits() -> Limits {
    Limits {
        passages: 1_000_000,
        store_bytes: 1 << 30,
        ..Limits::default()
    }
}

fn settings() -> Settings {
    Settings {
        limits: limits(),
        ..Settings::default()
    }
}

fn prepare(corpus: Corpus, size: usize, dir: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir(dir)?;
    let mut writer = Writer::open(dir, &settings())?;
    for i in 0..size {
        writer.replace(corpus.page(i))?;
    }
    let start = Instant::now();
    writer.commit()?;
    let commit_us = start.elapsed().as_micros();
    println!("{{\"commit_us\":{commit_us}}}");
    Ok(())
}

fn open_scan(dir: &Path) -> Result<(Scan, u128), Box<dyn Error>> {
    let start = Instant::now();
    let scan = Scan::open(dir, limits())?;
    Ok((scan, start.elapsed().as_micros()))
}

fn open(dir: &Path) -> Result<(), Box<dyn Error>> {
    let (_scan, open_us) = open_scan(dir)?;
    println!("{{\"open_us\":{open_us},\"hits\":0,\"checksum\":0}}");
    Ok(())
}

fn parse_mode(text: &str) -> Result<Match, Box<dyn Error>> {
    match text {
        "any" => Ok(Match::Any),
        "all" => Ok(Match::All),
        _ => Err(format!("unknown match mode {text}").into()),
    }
}

fn parse_each(text: &str) -> Result<Each, Box<dyn Error>> {
    match text {
        "passage" => Ok(Each::Passage),
        "text" => Ok(Each::Text),
        _ => Err(format!("unknown result mode {text}").into()),
    }
}

fn query(dir: &Path, text: &str, mode: Match, each: Each) -> Result<(), Box<dyn Error>> {
    let (scan, open_us) = open_scan(dir)?;
    let start = Instant::now();
    let found = scan.search_texts(text, mode, 3, each)?;
    let query_us = start.elapsed().as_micros();
    let checksum = found
        .iter()
        .fold(0_u64, |sum, hit| sum.wrapping_add(hit.found.score));
    println!(
        "{{\"open_us\":{open_us},\"query_us\":{query_us},\"hits\":{},\"checksum\":{checksum}}}",
        found.len()
    );
    Ok(())
}

fn series(dir: &Path, repeats: usize, specs: &[String]) -> Result<(), Box<dyn Error>> {
    let (scan, open_us) = open_scan(dir)?;
    for (index, spec) in specs.iter().enumerate() {
        let fields = spec.split('|').collect::<Vec<_>>();
        if fields.len() != 4 {
            return Err(format!("invalid query specification {spec}").into());
        }
        let mode = parse_mode(fields[2])?;
        let each = parse_each(fields[3])?;
        for _ in 0..repeats {
            let start = Instant::now();
            let found = scan.search_texts(fields[1], mode, 3, each)?;
            let query_us = start.elapsed().as_micros();
            let checksum = found
                .iter()
                .fold(0_u64, |sum, hit| sum.wrapping_add(hit.found.score));
            println!(
                "{{\"spec\":{index},\"open_us\":{open_us},\"query_us\":{query_us},\"hits\":{},\"checksum\":{checksum}}}",
                found.len()
            );
        }
    }
    Ok(())
}

fn usage() -> Box<dyn Error> {
    "usage: cost prepare CORPUS SIZE DIR | cost open DIR | cost query DIR QUERY any|all passage|text | cost series DIR REPEATS SPEC...".into()
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [command, corpus, size, dir] if command == "prepare" => {
            prepare(Corpus::parse(corpus)?, size.parse()?, Path::new(dir))
        }
        [command, dir] if command == "open" => open(Path::new(dir)),
        [command, dir, repeats, specs @ ..] if command == "series" => {
            series(Path::new(dir), repeats.parse()?, specs)
        }
        [command, dir, text, mode, each] if command == "query" => {
            query(Path::new(dir), text, parse_mode(mode)?, parse_each(each)?)
        }
        _ => Err(usage()),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
