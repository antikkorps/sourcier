//! `find` through the program itself, without `--from`: nothing here can
//! reach the network.
use super::{failure, run};
use indexall::{Page, Passage, Settings, Writer};

/// A store of this test alone, holding one page of two passages.
fn store(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sourcier-cli-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a directory nobody has yet");
    let passage = |text: &str, start| Passage {
        text: text.into(),
        start,
        end: start + text.len() as u64,
        preformatted: false,
    };
    let mut writer = Writer::open(&dir, &Settings::default()).unwrap();
    let page = Page {
        url: "https://a.test/comet".into(),
        title: "A \"comet\"".into(),
        retrieved_at: -3,
        page_sha256: "ab".repeat(32),
        passages: vec![passage("comet comet sun", 0), passage("cloud lake sun", 16)],
    };
    writer.replace(page).unwrap();
    writer.commit().unwrap();
    dir
}

#[test]
fn a_store_is_asked_and_the_lines_are_these() {
    let dir = store("asked");
    let out = run(&["find", "Comet?", "--store", dir.to_str().unwrap()]);
    assert!(out.status.success() && out.stderr.is_empty());
    // Two passages, `comet` twice in one of three words: ln(6/3) × 88/64.
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "{}\n{}{}{}\n",
            r#"{"schema":"sourcier-find-v2","type":"search","query":"Comet?","match":"any","same_text":"one","pages":1,"passages":2,"hits":1}"#,
            r#"{"schema":"sourcier-find-v2","type":"hit","rank":1,"score":953077374,"also":0,"url":"https://a.test/comet","title":"A \"comet\"","retrieved_at":-3,"page_sha256":""#,
            "ab".repeat(32),
            r#"","start":0,"end":15,"preformatted":false,"text":"comet comet sun"}"#
        )
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failures_say_why_with_their_code() {
    let dir = store("failures");
    let path = dir.to_str().unwrap();
    for (args, code, message) in [
        (vec!["find", "comet"], 2, "find requires --store"),
        (vec!["find", "--store", path], 2, "find requires a query"),
        (
            vec!["find", "...", "--store", path],
            2,
            "the query holds no word",
        ),
        (
            vec!["find", "\"comet", "--store", path],
            2,
            "a quote is opened and never closed",
        ),
        (
            vec!["find", "comet", "--store", "tests/pages"],
            1,
            "nothing was ever committed to this store",
        ),
    ] {
        let out = run(&args);
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("sourcier: {message}.\n"),
            "{args:?}"
        );
        assert!(out.stdout.is_empty());
        failure(out, code);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
