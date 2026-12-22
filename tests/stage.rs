use sourcier::*;

fn read(bytes: &[u8], passage: usize) -> Document {
    extract(
        bytes,
        "opaque",
        -1,
        Limits {
            page: 1024,
            url: 6,
            passage,
        },
    )
    .unwrap()
}

#[test]
fn body() {
    let doc = read(include_bytes!("pages/body.html"), 50);
    assert_eq!(doc.extracted_text, "Loose word now\nA & é B\nStill here");
}
#[test]
fn title() {
    assert_eq!(
        read(include_bytes!("pages/title.html"), 10).title,
        "One & two"
    );
    assert_eq!(read(include_bytes!("pages/plain.html"), 10).title, "");
}
const BLOCKS: &[u8] = include_bytes!("pages/blocks.html");
#[test]
fn passages() {
    let doc = read(BLOCKS, 8);
    let texts: Vec<_> = doc.passages.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "é", "Head", "A", "B", "C", "X", "Y", "Z", "Hi!", "abc def", "one two", "three", "ééé",
            "🙂abc"
        ]
    );
}
#[test]
fn offsets() {
    let doc = read(BLOCKS, 8);
    assert!(doc.passages.iter().any(|p| p.start == 3 && p.end == 7));
    for p in doc.passages {
        assert_eq!(
            doc.extracted_text.get(p.start..p.end),
            Some(p.text.as_str())
        );
    }
}
