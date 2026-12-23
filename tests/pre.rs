use sourcier::{Document, Limits, extract};

fn read(bytes: &[u8], passage: usize) -> Document {
    let limits = Limits {
        page: bytes.len(),
        url: 6,
        passage,
        depth: 64,
        tag: 1024,
        links: 10000,
    };
    extract(bytes, "source", 0, limits).unwrap()
}

#[test]
fn worked_example() {
    let doc = read(include_bytes!("pages/pre-split.html"), 8);
    let slices: Vec<_> = doc
        .passages
        .iter()
        .map(|p| (p.start, p.end, p.text.as_str()))
        .collect();
    assert_eq!(
        slices,
        [
            (0, 6, "a\n  bc"),
            (7, 14, "1234567"),
            (14, 17, "éZ"),
            (18, 19, "q")
        ]
    );
}

#[test]
fn layout_across_spans() {
    let doc = read(include_bytes!("pages/pre-layout.html"), 100);
    assert_eq!(
        doc.extracted_text,
        "é x\n  a  b&\n\tc\t d\n\n  end\nnext part"
    );
    assert_eq!(doc.passages.len(), 3);
    assert_eq!(doc.passages[1].start, 5);
}

#[test]
fn nested_and_open_blocks() {
    let doc = read(include_bytes!("pages/pre-nested.html"), 100);
    let texts: Vec<_> = doc.passages.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["X", "A\nB\nC", "Y", "1\n2\n3", "  open\n  still"]);
}

#[test]
fn blank_lines_and_exact_fit() {
    let doc = read(include_bytes!("pages/pre-blank.html"), 5);
    assert_eq!(doc.extracted_text, "one\n\nb\n\n\n\n\n  cc\néé\na b c d");
    let texts: Vec<_> = doc.passages.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["one", "b", "  cc", "éé", "a b c", "d"]);
}

#[test]
fn line_endings() {
    let doc = read(b"<pre>\r\nA\rB\r\nC\nD</pre>", 100);
    assert_eq!(doc.extracted_text, "A\nB\nC\nD");
}

#[test]
fn only_pre_preserves_layout() {
    for tag in ["listing", "xmp", "plaintext", "code"] {
        let html = format!("<{tag} style='white-space:pre'>  a  b\nc");
        assert_eq!(read(html.as_bytes(), 100).extracted_text, "a b c");
    }
}

#[test]
fn flags_follow_blocks() {
    let doc = read(include_bytes!("pages/pre-nested.html"), 100);
    let flags: Vec<_> = doc.passages.iter().map(|p| p.preformatted).collect();
    assert_eq!(flags, [false, true, false, true, true]);
    let pieces = read(include_bytes!("pages/pre-split.html"), 8);
    assert!(pieces.passages.iter().all(|p| p.preformatted));
}

#[test]
fn nested_breaks_with_trailing_space() {
    let doc = read(b"<pre>A<div> \t\nB</div>&#13;C</pre>", 100);
    assert_eq!(doc.extracted_text, "A\nB\nC");
}

#[test]
fn exact_fit_keeps_blank_lines() {
    let doc = read(include_bytes!("pages/pre-blank.html"), 6);
    assert_eq!(doc.passages[0].text, "one\n\nb");
    assert_eq!(doc.passages[1].text, "  cc");
}

#[test]
fn long_line_prefers_word_boundaries() {
    let doc = read(b"<pre>a bcde</pre>", 5);
    assert_eq!(doc.passages[0].text, "a");
    assert_eq!(doc.passages[1].text, "bcde");
}

#[test]
fn referenced_crlf_is_one_break() {
    let doc = read(b"<pre>a&#13;&#10;b</pre>", 5);
    assert_eq!(doc.extracted_text, "a\nb");
}

// Run in isolation so other tests do not compete for CPU or memory.
#[test]
#[ignore = "cargo test --release --test pre line_end_cost -- --ignored"]
fn line_end_cost() {
    fn best(pattern: &str) -> std::time::Duration {
        let html = format!("<pre>{}", pattern.repeat(256 * 1024));
        (0..7)
            .map(|_| {
                let start = std::time::Instant::now();
                drop(read(html.as_bytes(), html.len()));
                start.elapsed()
            })
            .min()
            .unwrap()
    }

    // Allow for per-token work in html5ever, but stay below the reported 50x.
    let letters = best("x");
    for pattern in ["\n", "\r"] {
        let lines = best(pattern);
        assert!(
            lines < letters * 25,
            "{pattern:?} took {lines:?}, letters took {letters:?}"
        );
    }
}
