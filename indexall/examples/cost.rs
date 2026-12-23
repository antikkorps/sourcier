//! Time of a scan at doubling sizes, for the pull request's report. Not a test.
use indexall::{Limits, Match, Query, Settings, rank};
use std::time::Instant;

fn main() {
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
