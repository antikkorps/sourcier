//! Deterministic model-based checks of writer histories.

use super::test_support::{Rng, committed, dir as new_dir, page};
use super::{FILE, Writer};
use crate::{Limits, Page, Passage, Scan, Settings};
use std::path::Path;

fn generated_page(rng: &mut Rng) -> Page {
    let url = format!("https://example.invalid/{}", rng.below(12));
    let count = rng.below(4) as usize;
    let mut at = 0;
    let mut passages = Vec::new();
    for _ in 0..count {
        let text = format!("w{} {}", rng.below(30), "é".repeat(rng.below(4) as usize));
        let start = at;
        let end = start + text.len() as u64;
        at = end + 1;
        passages.push(Passage {
            text,
            start,
            end,
            preformatted: rng.below(2) == 1,
        });
    }
    Page {
        url,
        title: format!("title {}", rng.below(5)),
        retrieved_at: rng.next() as i64,
        page_sha256: "0123456789abcdef".repeat(4),
        passages,
    }
}

fn replace_model(model: &mut Vec<Page>, page: Page) {
    model.retain(|old| old.url != page.url);
    if !page.passages.is_empty() {
        model.push(page);
    }
}

fn check_urls(writer: &Writer, model: &[Page]) {
    let got = writer.urls().collect::<Vec<_>>();
    let want = model.iter().map(|p| p.url.as_str()).collect::<Vec<_>>();
    assert_eq!(got, want);
}

fn seed_replacements(writer: &mut Writer, model: &mut Vec<Page>) {
    for text in ["first", "second"] {
        let page = page("repeat", text);
        writer.replace(page.clone()).unwrap();
        replace_model(model, page);
        check_urls(writer, model);
    }
}

fn check_commit(dir: &Path, model: &[Page]) -> (Vec<u8>, Vec<Page>) {
    let scan = Scan::open(dir, Limits::default()).unwrap();
    assert_eq!(scan.pages().unwrap(), model);
    let fresh = new_dir();
    let bytes = committed(&fresh, model);
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), bytes);
    (bytes, model.to_vec())
}

fn remove_generated(writer: &mut Writer, model: &mut Vec<Page>, rng: &mut Rng) {
    let url = generated_page(rng).url;
    writer.remove(&url).unwrap();
    model.retain(|p| p.url != url);
}

fn replace_generated(writer: &mut Writer, model: &mut Vec<Page>, rng: &mut Rng) {
    let page = generated_page(rng);
    writer.replace(page.clone()).unwrap();
    replace_model(model, page);
}

fn history_step(
    dir: &Path,
    writer: &mut Writer,
    model: &mut Vec<Page>,
    rng: &mut Rng,
    step: usize,
    last_committed: &mut Vec<u8>,
    committed_model: &mut Vec<Page>,
) {
    match step % 9 {
        0 => {
            writer.commit().unwrap();
            let (bytes, committed) = check_commit(dir, model);
            *last_committed = bytes;
            *committed_model = committed;
        }
        1 | 2 => remove_generated(writer, model, rng),
        _ => replace_generated(writer, model, rng),
    }
    check_urls(writer, model);
}

#[test]
fn writer_histories_match_an_independent_model() {
    let dir = new_dir();
    let mut rng = Rng::new(0x5eed_1234_5678_9abc);
    let mut writer = Writer::open(&dir, &Settings::default()).unwrap();
    let mut model = Vec::new();
    let mut last_committed = Vec::new();
    let mut committed_model = Vec::new();
    seed_replacements(&mut writer, &mut model);

    for step in 0..300 {
        history_step(
            &dir,
            &mut writer,
            &mut model,
            &mut rng,
            step,
            &mut last_committed,
            &mut committed_model,
        );
    }

    writer.replace(page("pending", "not committed")).unwrap();
    drop(writer);
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), last_committed);
    let reopened = Writer::open(&dir, &Settings::default()).unwrap();
    check_urls(&reopened, &committed_model);
}
