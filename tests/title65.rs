#![cfg(feature = "cli")]
use indexall::{Page, Passage, Settings, Writer};
use serde_json::Value;
use std::{path::Path, process::Command};

fn page(url: &str, title: &str, lines: &[&str]) -> Page {
    let mut start = 0;
    let passages = lines
        .iter()
        .map(|text| {
            let end = start + text.len() as u64;
            let p = Passage {
                text: text.to_string(),
                start,
                end,
                preformatted: false,
            };
            start = end + 1;
            p
        })
        .collect();
    Page {
        url: url.into(),
        title: title.into(),
        retrieved_at: 0,
        page_sha256: "0".repeat(64),
        passages,
    }
}

fn ask(dir: &Path, on: bool, args: &[&str]) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_sourcier"))
        .env("SOURCIER_EXPERIMENT_65", if on { "A" } else { "" })
        .args(["find", "amber", "--store"])
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .skip(1)
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}

fn fixture(name: &str) -> (std::path::PathBuf, Writer) {
    let dir = std::env::temp_dir().join(format!("title65-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut w = Writer::open(&dir, &Settings::default()).unwrap();
    w.replace(page(
        "https://a.test/1",
        "Amber | Guide",
        &["Amber", "Watch Amber", "Amber melts slowly."],
    ))
    .unwrap();
    w.replace(page(
        "https://a.test:443/2",
        "Ruby",
        &[
            "Ruby",
            "Watch Ruby",
            "The catalogue can be ordered by mail.",
        ],
    ))
    .unwrap();
    w.commit().unwrap();
    (dir, w)
}

#[test]
fn title_and_recurring_frame_move_before_cutoff_only_when_enabled() {
    let (dir, w) = fixture("cutoff");
    let base = ask(&dir, false, &[]);
    assert_eq!(base[0]["text"], "Amber");
    let best = ask(&dir, true, &["--hits", "1"]);
    assert_eq!(best[0], {
        let mut hit = base[2].clone();
        hit["rank"] = 1.into();
        hit
    });
    let all = ask(&dir, true, &["--same-text", "all"]);
    assert_eq!(all, ask(&dir, true, &[]));
    assert!(all[2]["score"].as_u64().unwrap() < base[1]["score"].as_u64().unwrap());
    drop(w);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unmarked_duplicate_protects_every_copy() {
    let (dir, mut w) = fixture("copy");
    w.replace(page("file:local/a", "Amber", &["Amber", "Watch Amber"]))
        .unwrap();
    w.commit().unwrap();
    for mode in ["one", "all"] {
        let args = ["--same-text", mode];
        assert_eq!(ask(&dir, true, &args), ask(&dir, false, &args));
    }
    drop(w);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn same_label_and_other_port_cannot_confirm_a_frame() {
    let (dir, mut w) = fixture("origin");
    w.remove("https://a.test:443/2");
    w.replace(page(
        "https://a.test:8443/2",
        "Ruby",
        &["Ruby", "Watch Ruby"],
    ))
    .unwrap();
    w.replace(page(
        "https://a.test/mirror",
        "Amber",
        &["Amber", "Watch Amber"],
    ))
    .unwrap();
    let mut pre = page("https://a.test/3", "Jet", &["Jet", "Watch Jet"]);
    pre.passages[1].preformatted = true;
    w.replace(pre).unwrap();
    w.commit().unwrap();
    let score = |on| {
        ask(&dir, on, &[])
            .into_iter()
            .find(|h| h["text"] == "Watch Amber")
            .unwrap()["score"]
            .clone()
    };
    assert_eq!(score(true), score(false));
    drop(w);
    std::fs::remove_dir_all(dir).unwrap();
}
