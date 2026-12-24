use sourcier::*;

const LIMITS: Limits = Limits {
    page: 10000,
    url: 8,
    passage: 100,
    depth: 20,
    attributes: 100,
    links: 10000,
};

fn read(bytes: &[u8], charset: Option<&str>, limits: Limits) -> Result<Document, ExtractError> {
    extract_with_kind(bytes, "url", 42, limits, PageKind::Text, charset)
}

#[test]
fn literal() {
    let bytes = b"<title>T</title><b>&amp;</b>";
    let html = extract(bytes, "url", 42, LIMITS).unwrap();
    assert_eq!(html.kind, PageKind::Html);
    assert_eq!(html.extracted_text, "&");
    let d = read(bytes, None, LIMITS).unwrap();
    assert_eq!(d.kind, PageKind::Text);
    assert_eq!(d.extracted_text.as_bytes(), bytes);
    assert_eq!(d.title, "");
    assert_eq!(d.page_sha256, html.page_sha256);
    assert_eq!(
        d.page_sha256,
        "8cedb9c4709c17c2e99fdd5acecd4c7ad1eb05a1c54ec851683f299a319ab7f2"
    );
    assert_eq!(
        format!("{d:?}"),
        format!("{:?}", read(bytes, None, LIMITS).unwrap())
    );
    assert_eq!((d.url.as_str(), d.retrieved_at), ("url", 42));
}

fn check(d: Document, expected: &[&str]) {
    assert!(d.passages.iter().all(|p| !p.text.trim().is_empty()));
    assert_eq!(d.passages.len(), expected.len());
    for (p, s) in d.passages.iter().zip(expected) {
        assert!(p.preformatted);
        assert_eq!(&d.extracted_text[p.start..p.end], *s);
        assert_eq!(p.text, *s);
    }
}

#[test]
fn paragraphs() {
    for end in ["\r", "\r\n", "\n"] {
        let raw = ["", "  a  b \t", "\tc", "\u{2003}", "", "d\u{a0}", ""].join(end);
        let d = read(raw.as_bytes(), None, LIMITS).unwrap();
        assert_eq!(d.extracted_text, "  a  b\n\tc\nd\u{a0}");
        check(d, &["  a  b\n\tc", "d\u{a0}"]);
    }
    check(read(b" \r\n\t\r\r", None, LIMITS).unwrap(), &[]);
    let s = "a\x0c\x0b\u{85}\u{2028}\u{2029}b";
    check(read(s.as_bytes(), None, LIMITS).unwrap(), &[s]);
}

#[test]
fn split_lines() {
    let d = read(
        "a\rb\r\ncd\n123éXYZ\nz".as_bytes(),
        None,
        Limits {
            passage: 4,
            ..LIMITS
        },
    )
    .unwrap();
    assert_eq!(d.extracted_text, "a\nb\ncd\n123éXYZ\nz");
    check(d, &["a\nb", "cd", "123", "éXY", "Z", "z"]);
}

#[test]
fn no_prescan() {
    for raw in [
        "<?xml version='1.0' encoding='latin1'?>é",
        "<meta charset=latin1>é",
    ] {
        let d = read(raw.as_bytes(), None, LIMITS).unwrap();
        assert_eq!(d.encoding.source, EncodingSource::Default);
        assert_eq!(d.extracted_text, raw);
    }
    assert_eq!(
        read(b"<\0?\0x\0", None, LIMITS).unwrap_err(),
        ExtractError::InvalidPage
    );
}

#[test]
fn decoding() {
    let d = read(b"\xff\xfeA\0", Some("unknown"), LIMITS).unwrap();
    assert_eq!(d.encoding.source, EncodingSource::Mark);
    assert_eq!(d.extracted_text, "A");
    let d = read(b"\x80", Some("latin1"), LIMITS).unwrap();
    assert_eq!(d.encoding.source, EncodingSource::Header);
    assert_eq!(d.extracted_text, "€");
    for n in 4090..4098 {
        let raw = format!("{}\r\nb", "a".repeat(n));
        let d = read(
            raw.as_bytes(),
            Some("latin1"),
            Limits {
                passage: 5000,
                ..LIMITS
            },
        )
        .unwrap();
        check(d, &[&raw.replace("\r\n", "\n")]);
    }
}

#[test]
fn errors() {
    use ExtractError::*;
    for (bytes, charset, err) in [
        (&b""[..], None, InvalidPage),
        (b"a\0\xff", None, InvalidPage),
        (b"a\xff\0", None, InvalidUtf8),
        (b"\xff\xfe\0\0", None, InvalidPage),
        (b"\xff\xfeA", None, InvalidByteSequence),
        (b"a", Some("unknown"), UnsupportedEncoding),
    ] {
        assert_eq!(read(bytes, charset, LIMITS).unwrap_err(), err);
    }
    for (limits, err) in [
        (
            Limits {
                attributes: 0,
                ..LIMITS
            },
            InvalidLimits,
        ),
        (Limits { depth: 0, ..LIMITS }, InvalidLimits),
        (Limits { page: 1, ..LIMITS }, PageTooLarge),
        (Limits { url: 2, ..LIMITS }, UrlTooLong),
    ] {
        assert_eq!(read(b"ab", None, limits).unwrap_err(), err);
    }
    check(
        read(
            b"<p a b><p>",
            None,
            Limits {
                attributes: 1,
                depth: 1,
                ..LIMITS
            },
        )
        .unwrap(),
        &["<p a b><p>"],
    );
}

#[test]
fn oversized_lines_use_prose_cuts() {
    for (line, limit, pieces) in [
        ("  One. Two three\nx", 11, &["  One.", "Two three", "x"][..]),
        ("  one   two three", 7, &["  one", "two", "three"]),
        ("one\ttwo three", 6, &["one", "two", "three"]),
        ("abcdefghij", 4, &["abcd", "efgh", "ij"]),
        ("abcéxyz", 4, &["abc", "éxy", "z"]),
        ("        alpha beta gamma", 12, &["alpha beta", "gamma"]),
        ("    abcd next", 8, &["    abcd", "next"]),
        ("  word", 5, &["word"]),
        ("  abcdef", 5, &["abcde", "f"]),
        ("      abcdef", 4, &["abcd", "ef"]),
        ("one two\nx", 7, &["one two", "x"]),
    ] {
        let limits = Limits {
            passage: limit,
            ..LIMITS
        };
        let html = format!("<pre>{line}</pre>");
        for d in [
            read(line.as_bytes(), None, limits).unwrap(),
            extract(html.as_bytes(), "url", 42, limits).unwrap(),
        ] {
            assert_eq!(d.extracted_text, line);
            check(d, pieces);
        }
    }
}
