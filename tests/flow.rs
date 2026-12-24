use sourcier::*;

fn document(bytes: &[u8]) -> Document {
    extract(
        bytes,
        "source",
        0,
        Limits {
            page: 1024,
            depth: 64,
            attributes: 1024,
            links: 10000,
            url: 6,
            passage: 32,
        },
    )
    .unwrap()
}

#[test]
fn flow() {
    let doc = document(include_bytes!("pages/flow.html"));
    let texts: Vec<_> = doc.passages.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(
        texts,
        ["Hello", "world", "a", "x", "term", "def", "ab", "a b"]
    );
}

#[test]
fn sections() {
    let doc = document(include_bytes!("pages/sections.html"));
    let labels: Vec<_> = (1..=41).map(|n| n.to_string()).collect();
    assert_eq!(doc.extracted_text, labels.join("\n"));
}

#[test]
fn excluded() {
    let doc = document(include_bytes!("pages/excluded.html"));
    assert_eq!(doc.extracted_text, "x\ny");
    assert!(doc.title.is_empty());
}

#[test]
fn misplaced_table_content_retains_order() {
    let doc = document(include_bytes!("pages/foster.html"));
    assert_eq!(doc.extracted_text, "abc\ncell\ntail");
}
