//! Timings of the index of #87 beside the scan, on a store the cost example
//! prepared. `index87 build DIR`, `index87 open DIR`, `index87 query DIR TEXT`.

use indexall::{Each, IndexedScan, Limits, Match, Scan, Settings, write_index};
use std::path::Path;
use std::time::Instant;

fn settings() -> Settings {
    let mut settings = Settings::default();
    settings.limits.passages = 1_000_000;
    settings.limits.store_bytes = 1 << 30;
    settings
}

fn ms(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1e3
}

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[1]);
    let limits: Limits = settings().limits;
    match args[0].as_str() {
        "build" => {
            let start = Instant::now();
            let path = write_index(dir, limits).expect("an index");
            let (store, index) = (dir.join("passages.bin"), path);
            let size = |p: &Path| std::fs::metadata(p).expect("a file").len();
            println!(
                "build {:.1} ms | store {} bytes | index {} bytes",
                ms(start),
                size(&store),
                size(&index)
            );
        }
        "open" => {
            let start = Instant::now();
            let _index =
                IndexedScan::open(&dir.join("passages.idx"), settings()).expect("an index");
            let opened = ms(start);
            let start = Instant::now();
            let _scan = Scan::open(dir, limits).expect("a store");
            println!("open: index {opened:.2} ms | scan {:.1} ms", ms(start));
        }
        _ => {
            let start = Instant::now();
            let index = IndexedScan::open(&dir.join("passages.idx"), settings()).expect("an index");
            let opened = ms(start);
            let start = Instant::now();
            let first = index.search(&args[2], Match::Any, 10, false).expect("hits");
            let cold = ms(start);
            let again = (0..21).map(|_| {
                let start = Instant::now();
                index.search(&args[2], Match::Any, 10, false).expect("hits");
                ms(start)
            });
            let warm = median(again.collect());
            let scan = Scan::open(dir, limits).expect("a store");
            let by_scan = (0..5).map(|_| {
                let start = Instant::now();
                scan.search_texts(&args[2], Match::Any, 10, Each::Text)
                    .expect("hits");
                ms(start)
            });
            println!(
                "{:?}: {} hits | index: open {opened:.2} ms, first query {cold:.3} ms, then {warm:.3} ms | scan query {:.3} ms",
                args[2],
                first.len(),
                median(by_scan.collect())
            );
        }
    }
}
