//! Time of a scan at doubling sizes, for the pull request's report. Not a test.
use indexall::{Limits, Match, Query, Settings, rank};
use std::time::Instant;

/// A query far over the word limit is refused in time proportional to its length.
fn refusals() {
    let limits = Limits {
        query_bytes: 1 << 20,
        ..Limits::default()
    };
    let s = Settings {
        limits,
        ..Settings::default()
    };
    for count in [2_000, 4_000, 8_000, 16_000] {
        let text: String = (0..count).map(|i| format!("w{i:05} ")).collect();
        let t = Instant::now();
        let refused = Query::parse(&text, Match::Any, &s).is_err();
        println!(
            "{count} words refused ({refused}): {:.2} ms",
            t.elapsed().as_secs_f64() * 1e3
        );
    }
}

/// Every passage holds the 32 words asked for: every clause is scored everywhere.
fn dense() {
    let s = Settings::default();
    let words: String = (0..32).map(|j| format!("w{j} ")).collect();
    for size in [25_000usize, 50_000, 100_000] {
        let texts: Vec<String> = (0..size).map(|i| format!("{words}x{}", i % 7)).collect();
        let passages: Vec<&str> = texts.iter().map(String::as_str).collect();
        let q = Query::parse(&words, Match::Any, &s).unwrap();
        let t = Instant::now();
        let hits = rank(&passages, &q, 3, &s).unwrap();
        println!(
            "{size} dense 32 words: {:.1} ms, first {:?}",
            t.elapsed().as_secs_f64() * 1e3,
            hits.iter()
                .map(|h| (h.passage, h.score))
                .collect::<Vec<_>>()
        );
    }
}

fn main() {
    refusals();
    dense();
    let limits = Limits {
        passages: 1_000_000,
        ..Limits::default()
    };
    let s = Settings {
        limits,
        ..Settings::default()
    };
    let vocabulary: Vec<String> = (0..5000).map(|i| format!("w{i}")).collect();
    for size in [12_500usize, 25_000, 50_000, 100_000, 200_000] {
        // 24 words per passage; "the" in each, "sun" in a tenth, one rare word.
        let texts: Vec<String> = (0..size)
            .map(|i| {
                let mut t = String::from("the ");
                if i % 10 == 0 {
                    t.push_str("sun ");
                }
                for j in 0..22 {
                    t.push_str(&vocabulary[(i * 31 + j * 17) % 5000]);
                    t.push(' ');
                }
                t
            })
            .collect();
        let passages: Vec<&str> = texts.iter().map(String::as_str).collect();
        let common: String = (0..32).map(|j| format!("w{} ", j * 3)).collect();
        for (name, text) in [
            ("rare", "w4999"),
            ("tenth", "sun"),
            ("every", "the"),
            ("32 words", common.as_str()),
            ("phrase", "\"the sun\""),
        ] {
            let q = Query::parse(text, Match::Any, &s).unwrap();
            let t = Instant::now();
            let hits = rank(&passages, &q, 3, &s).unwrap();
            println!(
                "{size} {name}: {:.1} ms, {} hits",
                t.elapsed().as_secs_f64() * 1e3,
                hits.len()
            );
        }
    }
}
