#![cfg(feature = "cli")]
use std::{
    fs,
    process::{Command, Output},
};
const BIN: &str = env!("CARGO_BIN_EXE_sourcier");
const FILE: &str = "tests/pages/demo.html";
fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn extract(path: &str, url: &str) -> Command {
    let mut c = Command::new(BIN);
    c.args(["extract", path, "--url", url, "--time", "1700000000"]);
    c
}

#[test]
fn golden() {
    for _ in 0..2 {
        let out = extract(FILE, "https://example.org/a").output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            include_str!("cli/demo.jsonl")
        );
    }
}

#[test]
fn reconstruct_every_page() {
    let limits = sourcier::Limits {
        page: 4194304,
        url: 8192,
        passage: 4,
        depth: 128,
        attributes: 16384,
        links: 10000,
    };
    for entry in fs::read_dir("tests/pages").unwrap() {
        let path = entry.unwrap().path();
        let mut cmd = extract(path.to_str().unwrap(), "u");
        cmd.args(["--passage-bytes", "4"]);
        match sourcier::extract(&fs::read(&path).unwrap(), "u", 0, limits) {
            Ok(doc) => {
                let notice = if doc.passages.is_empty() {
                    no_text::NOTICE
                } else {
                    ""
                };
                assert_eq!(rebuild(cmd, notice), doc.extracted_text, "{path:?}");
            }
            Err(_) => failure(cmd.output().unwrap(), 3),
        }
    }
}

fn rebuild(mut cmd: Command, notice: &str) -> String {
    let out = cmd.output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stderr, notice.as_bytes());
    let json = std::str::from_utf8(&out.stdout).unwrap();
    let mut lines = json.lines().map(|line| {
        let record: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(record["schema"], "sourcier-v2");
        record
    });
    let doc = lines.next().unwrap();
    assert_eq!(doc["type"], "document");
    assert_eq!(
        doc["chain"].as_array().unwrap().as_slice(),
        std::slice::from_ref(&doc["url"])
    );
    let mut text = String::new();
    for p in lines {
        if p["type"] == "link" {
            continue;
        }
        assert_eq!(p["type"], "passage");
        text.push_str(p["before"].as_str().unwrap());
        assert_eq!(p["start"], text.len());
        text.push_str(p["text"].as_str().unwrap());
        assert_eq!(p["end"], text.len());
    }
    text.push_str(doc["after"].as_str().unwrap());
    assert_eq!(doc["text_bytes"], text.len());
    text
}

fn failure(out: Output, code: i32) {
    assert_eq!(out.status.code(), Some(code));
    assert!(out.stdout.is_empty());
    let msg = std::str::from_utf8(&out.stderr)
        .unwrap()
        .strip_suffix('\n')
        .unwrap();
    assert!(!msg.is_empty() && !msg.chars().any(char::is_control));
}

#[test]
fn errors() {
    for args in [
        vec!["extract"],
        vec!["fetch", "u", "--time"],
        vec!["fetch", "u", "--time", "1", "--time", "2"],
        vec!["fetch", "u", "--allowed", "https:0"],
        vec!["fetch", "u", "--robots-bytes", "511999"],
        vec!["fetch", "u", "--depth", "0"],
        vec!["fetch", "u", "--kind", "html"],
    ] {
        failure(run(&args), 2);
    }
    failure(extract("missing", "u").output().unwrap(), 1);
    failure(extract("tests/pages", "u").output().unwrap(), 1);
    failure(
        extract(FILE, "u")
            .args(["--page-bytes", "5"])
            .output()
            .unwrap(),
        3,
    );
    failure(run(&["fetch", "file:///tmp/\x1b[31m"]), 3);
}

#[test]
fn literal_text_and_escaping() {
    let url = "a\"\\\u{1}\u{8}\u{c}\n\r\t\u{2028}\u{2029}😀";
    let mut cmd = extract(FILE, url);
    cmd.args(["--kind", "text"]);
    assert_eq!(rebuild(cmd, ""), fs::read_to_string(FILE).unwrap());
    let out = String::from_utf8(extract(FILE, url).output().unwrap().stdout).unwrap();
    assert!(out.contains(r#"a\"\\\u0001\b\f\n\r\t\u2028\u2029😀"#));
}

#[test]
fn closed_pipe() {
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let out = extract(FILE, "u").stdout(w).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stderr.is_empty());
}

#[test]
fn unicode_and_controls_in_passages() {
    let path = "tests/cli/controls.txt";
    let mut cmd = extract(path, "u");
    cmd.args(["--kind", "text"]);
    assert_eq!(rebuild(cmd, ""), fs::read_to_string(path).unwrap());
}

#[path = "cli/find.rs"]
mod find;
#[path = "cli/no_text.rs"]
mod no_text;
#[path = "cli/usage.rs"]
mod usage;

#[test]
fn separator_requires_a_final_operand() {
    failure(extract(FILE, "u").arg("--").output().unwrap(), 2);
}

#[test]
fn link_lines() {
    for _ in 0..2 {
        let out = run(&[
            "extract",
            "tests/pages/link.html",
            "--url",
            "https://example.org/a",
            "--time",
            "0",
        ]);
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            include_str!("cli/link.jsonl")
        );
    }
    assert_eq!(
        rebuild(
            extract("tests/pages/link.html", "https://example.org/a"),
            ""
        ),
        "Café\nB"
    );
}

#[test]
fn link_limit() {
    let path = "tests/pages/limit-links.html";
    for (value, code) in [("0", 2), ("1", 3)] {
        let out = extract(path, "u")
            .args(["--links", value])
            .output()
            .unwrap();
        if code == 3 {
            assert!(String::from_utf8_lossy(&out.stderr).contains("link count limit"));
        }
        failure(out, code);
    }
    let out = extract(path, "u")
        .args(["--links", "2", "--url-bytes", "8"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains(r#""links_too_long":1"#));
    assert_eq!(s.lines().count(), 2);
}

#[test]
fn combined_address_failure_has_no_output() {
    let source = format!("https://e.test/{}/dir/p", "a".repeat(100));
    let out = extract("tests/pages/bases.html", &source)
        .args(["--page-bytes", "140"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("combined link URLs"));
    failure(out, 3);
}
