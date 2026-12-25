//! The index of #87 against the scan: the same passages, the same scores to
//! the billionth, the same order, on stores drawn at random.

mod common;

use common::{dir, page};
use indexall::{Each, IndexedScan, Limits, Match, Scan, Settings, Writer, write_index};

/// A small generator of its own: the same stores at every run.
struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }
    fn word(&mut self) -> String {
        // A few words are everywhere, most are rare, as in a text.
        let k = self.below(100);
        let n = if k < 40 {
            self.below(4)
        } else {
            4 + self.below(60)
        };
        const ACCENTS: [&str; 4] = ["été", "Éte", "naïve", "où"];
        if n == 7 {
            ACCENTS[self.below(4) as usize].to_string()
        } else {
            format!("w{n}")
        }
    }
    fn text(&mut self) -> String {
        let n = 1 + self.below(9);
        (0..n).map(|_| self.word()).collect::<Vec<_>>().join(" ")
    }
}

type Row = (String, String, u64, u64, usize);

fn both(seed: u64) -> (Scan, IndexedScan, Draw, common::TestDir) {
    let (d, mut draw) = (dir(), Draw(seed));
    let mut writer = Writer::open(&d, &Settings::default()).unwrap();
    for p in 0..(2 + draw.below(12)) {
        let texts: Vec<String> = (0..1 + draw.below(8)).map(|_| draw.text()).collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        writer
            .replace(page(&format!("https://site.example/{p}"), &texts))
            .unwrap();
    }
    writer.commit().unwrap();
    let path = write_index(&d, Limits::default()).unwrap();
    let scan = Scan::open(&d, Limits::default()).unwrap();
    let index = IndexedScan::open(&path, Settings::default()).unwrap();
    (scan, index, draw, d)
}

fn by_scan(
    scan: &Scan,
    query: &str,
    mode: Match,
    hits: usize,
    each: Each,
) -> Result<Vec<Row>, String> {
    let found = scan
        .search_texts(query, mode, hits, each)
        .map_err(|e| e.to_string())?;
    let row = |c: &indexall::Counted| {
        let (page, passage) = (c.found.page, c.found.passage);
        (
            page.url.clone(),
            passage.text.clone(),
            passage.start,
            c.found.score,
            c.also,
        )
    };
    Ok(found.iter().map(row).collect())
}

fn by_index(
    index: &IndexedScan,
    query: &str,
    mode: Match,
    hits: usize,
    each: Each,
) -> Result<Vec<Row>, String> {
    let found = index
        .search(query, mode, hits, each == Each::Passage)
        .map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .map(|f| (f.url, f.text, f.start, f.score, f.also))
        .collect())
}

#[test]
fn the_index_gives_what_the_scan_gives_on_stores_drawn_at_random() {
    let mut asked = 0;
    for seed in 0..300 {
        // The folder lives as long as what was opened in it.
        let (scan, index, mut draw, _dir) = both(seed);
        for _ in 0..12 {
            let mut query = draw.text();
            if draw.below(3) == 0 {
                query = format!("\"{}\" {}", draw.text(), draw.word());
            }
            let mode = if draw.below(2) == 0 {
                Match::Any
            } else {
                Match::All
            };
            let each = if draw.below(2) == 0 {
                Each::Text
            } else {
                Each::Passage
            };
            let hits = 1 + draw.below(12) as usize;
            let want = by_scan(&scan, &query, mode, hits, each);
            assert_eq!(
                by_index(&index, &query, mode, hits, each),
                want,
                "seed {seed}: {query:?}"
            );
            asked += usize::from(want.is_ok_and(|rows| !rows.is_empty()));
        }
    }
    assert!(asked > 1500, "{asked} queries found something");
}
