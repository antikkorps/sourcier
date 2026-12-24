use sourcier::*;

fn read(bytes: &[u8], passage: usize) -> Document {
    extract(
        bytes,
        "opaque",
        -1,
        Limits {
            page: 1024,
            depth: 64,
            attributes: 1024,
            links: 10000,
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
const PLAIN: &[u8] = include_bytes!("pages/plain.html");
const BOM: &[u8] = include_bytes!("pages/bom.html");
#[test]
fn fingerprint() {
    assert_eq!(
        read(PLAIN, 8).page_sha256,
        "a7a39b72f29718e653e73503210fbb597057b7a1c77d1fe321a1afcff041d4e1"
    );
    assert_eq!(
        read(include_bytes!("pages/case.html"), 8).page_sha256,
        "3fee95da5ab69ebfdc16ec892b754105a11c20203054a6c6bcc0a60176891043"
    );
    assert_eq!(
        read(BOM, 8).page_sha256,
        "d5fd93ef95d87faec597d22b5375a6a169ce0e3a113efb19ff3ceee39883b118"
    );
}
const LIMITS: Limits = Limits {
    page: 100,
    depth: 64,
    attributes: 1024,
    links: 10000,
    url: 6,
    passage: 4,
};
#[test]
fn encoding() {
    for bytes in [
        include_bytes!("pages/le.html").as_slice(),
        include_bytes!("pages/be.html"),
    ] {
        assert_eq!(
            extract(bytes, "source", 0, LIMITS).unwrap_err(),
            ExtractError::InvalidByteSequence
        );
    }
    assert_eq!(
        extract(include_bytes!("pages/invalid.html"), "source", 0, LIMITS).unwrap_err(),
        ExtractError::InvalidUtf8
    );
    assert_eq!(read(BOM, 8).extracted_text, "simple");
}
#[test]
fn limits() {
    use ExtractError::*;
    let exact = Limits { page: 6, ..LIMITS };
    let error = |limits| extract(PLAIN, "opaque", 0, limits).unwrap_err();
    assert_eq!(error(Limits { page: 5, ..exact }), PageTooLarge);
    assert_eq!(error(Limits { url: 5, ..exact }), UrlTooLong);
    for limits in [
        Limits { page: 0, ..exact },
        Limits { url: 0, ..exact },
        Limits {
            passage: 3,
            ..exact
        },
        Limits {
            passage: 0,
            ..exact
        },
    ] {
        assert_eq!(error(limits), InvalidLimits);
    }
    for bytes in [
        include_bytes!("pages/empty.html").as_slice(),
        include_bytes!("pages/nul.html"),
    ] {
        assert_eq!(extract(bytes, "opaque", 0, exact).unwrap_err(), InvalidPage);
    }
    assert_eq!(extract(PLAIN, "", 0, exact).unwrap_err(), EmptyUrl);
    let doc = extract(PLAIN, "opaque", -1, exact).unwrap();
    assert_eq!(doc.extracted_text, "simple");
    assert_eq!((doc.url.as_str(), doc.retrieved_at), ("opaque", -1));
}
#[test]
fn malformed() {
    assert_eq!(
        read(include_bytes!("pages/broken.html"), 20).extracted_text,
        "first\nnext word"
    );
}
fn field(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}
fn encode(doc: Document) -> Vec<u8> {
    let mut out = doc.retrieved_at.to_le_bytes().to_vec();
    field(&mut out, doc.encoding.name);
    field(&mut out, &format!("{:?}", doc.encoding.source));
    for value in [doc.url, doc.title, doc.extracted_text, doc.page_sha256] {
        field(&mut out, &value);
    }
    for p in doc.passages {
        out.extend((p.start as u64).to_le_bytes());
        out.extend((p.end as u64).to_le_bytes());
        field(&mut out, &p.text);
        out.push(u8::from(p.preformatted));
    }
    out
}
#[test]
fn deterministic() {
    let run = || encode(read(BLOCKS, 8));
    let a = run();
    let b = run();
    assert_eq!(a.iter().zip(&b).position(|(x, y)| x != y), None);
    assert_eq!(a.len(), b.len());
}

#[test]
fn empty_labels() {
    assert_eq!(
        read(include_bytes!("pages/empty-label.html"), 4).extracted_text,
        "ok"
    );
}
