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
