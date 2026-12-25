//! A search that demotes the passages that only name their page (#65,
//! measures/relevance/PROPOSAL-65.md, rule A).

mod common;

use common::{dir, page};
use indexall::{Each, Limits, Match, Page, Scan, Settings, Writer};

fn titled(url: &str, title: &str, texts: &[&str]) -> Page {
    Page {
        title: title.into(),
        ..page(url, texts)
    }
}

fn scans(pages: &[Page]) -> (Scan, Scan) {
    let d = dir();
    let mut writer = Writer::open(&d, &Settings::default()).unwrap();
    for p in pages {
        writer.replace(p.clone()).unwrap();
    }
    writer.commit().unwrap();
    let open = || Scan::open(&d, Limits::default()).unwrap();
    let both = (open(), open().demoting_labels());
    std::fs::remove_dir_all(&d).unwrap();
    both
}

/// Two pages of a site. A label is scored one mean passage longer, 3.6
/// words here: it passes behind a sentence of two words, not behind one of
/// six, so the sentences are short and a long passage sets the mean.
fn stones() -> Vec<Page> {
    let long = "The collection is open every day but the first Monday of a month";
    let amber = [
        "Amber",
        "Watch Amber",
        "Amber melts.",
        "Share this page",
        long,
    ];
    let indigo = [
        "Indigo",
        "Watch Indigo",
        "Indigo dyes.",
        "Share this page",
        long,
    ];
    vec![
        titled("https://stones.example/amber", "Amber | Stones", &amber),
        titled("https://stones.example/indigo", "Indigo | Stones", &indigo),
    ]
}

fn texts(scan: &Scan, query: &str) -> Vec<(String, u64)> {
    let found = scan
        .search_texts(query, Match::Any, 10, Each::Text)
        .unwrap();
    let hit = |c: &indexall::Counted| (c.found.passage.text.clone(), c.found.score);
    found.iter().map(hit).collect()
}

#[test]
fn the_sentence_about_a_page_passes_its_label_and_the_notice_quoting_it() {
    let (default, demoting) = scans(&stones());
    let first = |scan: &Scan| texts(scan, "amber")[0].0.clone();
    assert_eq!(first(&default), "Amber");
    assert_eq!(first(&demoting), "Amber melts.");
    let order: Vec<String> = texts(&demoting, "amber").into_iter().map(|t| t.0).collect();
    assert_eq!(order, ["Amber melts.", "Amber", "Watch Amber"]);
}

#[test]
fn a_demoted_passage_is_still_found_and_every_other_score_is_what_it_was() {
    let (default, demoting) = scans(&stones());
    let (before, after) = (
        texts(&default, "amber watch share"),
        texts(&demoting, "amber watch share"),
    );
    assert_eq!(before.len(), after.len());
    let score = |found: &[(String, u64)], text: &str| found.iter().find(|t| t.0 == text).unwrap().1;
    for kept in ["Amber melts.", "Share this page"] {
        assert_eq!(score(&before, kept), score(&after, kept), "{kept}");
    }
    for demoted in ["Amber", "Watch Amber", "Watch Indigo"] {
        assert!(
            score(&after, demoted) < score(&before, demoted),
            "{demoted}"
        );
    }
}

#[test]
fn a_scan_that_was_not_asked_demotes_nothing() {
    let (default, _) = scans(&stones());
    let again = scans(&stones()).0;
    assert_eq!(texts(&default, "amber"), texts(&again, "amber"));
    let found = default.search("amber", Match::Any, 3).unwrap();
    assert_eq!(found[0].passage.text, "Amber");
}
