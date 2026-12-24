use sourcier::*;
use std::fs;

fn expected_error(name: &str) -> Option<ExtractError> {
    use ExtractError::*;
    match name {
        "empty.html" | "nul.html" => Some(InvalidPage),
        "attribute-tail.html" | "invalid.html" | "deep-tail.html" => Some(InvalidUtf8),
        "deep-sjis.html" | "short-sjis.html" => Some(InvalidByteSequence),
        "be.html" | "le.html" | "bad-sjis.html" => Some(InvalidByteSequence),
        "conflict.html" | "stretch.html" => Some(InvalidUtf8),
        _ => None,
    }
}

fn check_passages(doc: Document, limit: usize, name: &str) {
    assert_eq!(
        doc.passages.is_empty(),
        doc.extracted_text.trim().is_empty(),
        "{name}"
    );
    for p in doc.passages {
        assert!(!p.text.trim().is_empty(), "{name}");
        assert!((1..=limit).contains(&p.text.len()), "{name}");
        assert_eq!(
            doc.extracted_text.get(p.start..p.end),
            Some(p.text.as_str()),
            "{name}"
        );
    }
}

#[test]
fn every_fixture_obeys_byte_bounds() {
    let mut pages: Vec<_> = fs::read_dir("tests/pages")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    pages.sort();
    assert!(!pages.is_empty());
    for path in pages {
        let bytes = fs::read(&path).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        for passage in [4, 5, 8, 32] {
            let limits = Limits {
                page: bytes.len().max(1),
                url: 6,
                passage,
                depth: 64,
                attributes: 1024,
                links: 10000,
            };
            let result = extract(&bytes, "source", 0, limits);
            match expected_error(name) {
                Some(e) => assert_eq!(result.unwrap_err(), e, "{name}"),
                None => check_passages(result.unwrap(), passage, name),
            }
        }
    }
}

#[test]
fn whitespace_only_pre_between_prose_blocks() {
    let limits = Limits {
        page: 100,
        url: 8,
        passage: 8,
        depth: 10,
        attributes: 64,
        links: 10000,
    };
    let doc = extract(b"<p>one</p><pre>&nbsp;</pre><p>two</p>", "url", 0, limits).unwrap();
    check_passages(doc, limits.passage, "mixed blocks");
}
