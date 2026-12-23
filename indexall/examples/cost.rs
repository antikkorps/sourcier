//! Time of a query on a store at doubling sizes, for a pull request's
//! report: `cargo run --release -p indexall --example cost`. Not a test.
use indexall::{Limits, Match, Page, Passage, Scan, Settings, Writer};
use std::time::Instant;

fn pages(size: usize) -> Vec<Page> {
    // 24 words a passage: "the" in each, "sun" in a tenth, the rest from 5,000 words.
    let text = |i: usize| {
        let mut t = String::from(if i.is_multiple_of(10) {
            "the sun "
        } else {
            "the "
        });
        (0..22).for_each(|j| t.push_str(&format!("w{} ", (i * 31 + j * 17) % 5000)));
        t
    };
    let passage = |i: usize| {
        let text = text(i);
        Passage {
            start: 0,
            end: text.len() as u64,
            text,
            preformatted: false,
        }
    };
    (0..size)
        .map(|i| Page {
            url: format!("https://example.invalid/{i}"),
            title: String::new(),
            retrieved_at: 0,
            page_sha256: "0".repeat(64),
            passages: vec![passage(i)],
        })
        .collect()
}

/// Every passage holds the 32 words asked for: every clause is scored everywhere.
fn dense(settings: &Settings) {
    let words: String = (0..32).map(|j| format!("w{j} ")).collect();
    for size in [50_000, 100_000] {
        let dir =
            std::env::temp_dir().join(format!("indexall-cost-dense-{size}-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("a directory nobody has yet: remove it or run again");
        let mut writer = Writer::open(&dir, settings).unwrap();
        for i in 0..size {
            let text = format!("{words}x{}", i % 7);
            let passage = Passage {
                start: 0,
                end: text.len() as u64,
                text,
                preformatted: false,
            };
            let url = format!("https://example.invalid/{i}");
            writer
                .replace(Page {
                    url,
                    title: String::new(),
                    retrieved_at: 0,
                    page_sha256: "0".repeat(64),
                    passages: vec![passage],
                })
                .unwrap();
        }
        writer.commit().unwrap();
        let scan = Scan::open(&dir, settings.limits).unwrap();
        let t = Instant::now();
        let found = scan.search(&words, Match::Any, 3).unwrap();
        let first: Vec<_> = found
            .iter()
            .map(|f| (f.page.url.rsplit('/').next().unwrap(), f.score))
            .collect();
        println!(
            "{size} dense 32 words: {:.1} ms, first {first:?}",
            t.elapsed().as_secs_f64() * 1e3
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

fn main() {
    let limits = Limits {
        passages: 400_000,
        store_bytes: 1 << 30,
        ..Limits::default()
    };
    let settings = Settings {
        limits,
        ..Settings::default()
    };
    dense(&settings);
    let common: String = (0..32).map(|j| format!("w{} ", j * 3)).collect();
    for size in [50_000, 100_000, 200_000] {
        let dir = std::env::temp_dir().join(format!("indexall-cost-{size}-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("a directory nobody has yet: remove it or run again");
        let mut writer = Writer::open(&dir, &settings).unwrap();
        pages(size)
            .into_iter()
            .for_each(|p| writer.replace(p).unwrap());
        let t = Instant::now();
        writer.commit().unwrap();
        let commit = t.elapsed();
        let t = Instant::now();
        let scan = Scan::open(&dir, limits).unwrap();
        println!(
            "{size}: commit {:.0} ms, open {:.0} ms",
            commit.as_secs_f64() * 1e3,
            t.elapsed().as_secs_f64() * 1e3
        );
        for (name, text) in [
            ("rare", "w4999"),
            ("tenth", "sun"),
            ("every", "the"),
            ("32 words", common.as_str()),
            ("phrase", "\"the sun\""),
        ] {
            let t = Instant::now();
            let found = scan.search(text, Match::Any, 3).unwrap();
            println!(
                "  {name}: {:.1} ms, {} found",
                t.elapsed().as_secs_f64() * 1e3,
                found.len()
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
