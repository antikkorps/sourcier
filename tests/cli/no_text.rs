use super::extract;

const FILE: &str = "tests/cli/no-text.html";
pub(super) const NOTICE: &str = "sourcier: the page holds no text. Its content may be put in by a script, which this tool does not run.\n";

#[test]
fn empty_extract_reports_the_page_and_succeeds() {
    let out = extract(FILE, "u").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json = String::from_utf8(out.stdout).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(doc["schema"], "sourcier-v2");
    assert_eq!(doc["type"], "document");
    assert_eq!(doc["text_bytes"], 0);
    assert_eq!(String::from_utf8(out.stderr).unwrap(), NOTICE);
}

#[test]
fn extract_reports_a_page_with_only_spaces() {
    let out = extract("tests/pages/only-space.html", "u")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["type"], "document");
    assert_eq!(doc["text_bytes"], 2);
    assert_eq!(doc["after"], "\u{a0}");
    assert_eq!(String::from_utf8(out.stderr).unwrap(), NOTICE);
}

#[test]
fn empty_extract_reports_the_page_even_if_stdout_fails() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = extract(FILE, "u").stdout(writer).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stderr).unwrap(), NOTICE);
}
