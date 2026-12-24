use sourcier::*;
const L: Limits = Limits {
    page: 100000,
    url: 8,
    depth: 20,
    passage: 4,
    attributes: 128,
    links: 10000,
};
fn read(b: &[u8]) -> Document {
    extract(b, "u", 0, L).unwrap()
}
#[test]
fn legacy() {
    let b = include_bytes!("pages/western.html");
    let d = read(b);
    assert_eq!(d.title, "Café");
    assert_eq!(d.extracted_text, "€té");
    assert_eq!(d.passages[0].text, "€t");
    assert_eq!(d.passages[1].start, 4);
    assert_eq!(
        d.page_sha256,
        "fd29862fcbd6ec84bfd874ae95708fe2ad240eb81829953ce3519f1c2f84521f"
    );
}
#[test]
fn precedence() {
    assert_eq!(
        read(include_bytes!("pages/marked.html")).extracted_text,
        "ok"
    );
    assert_eq!(
        read(include_bytes!("pages/foreign.html")).extracted_text,
        "café"
    );
}
#[test]
fn marks() {
    for b in [
        include_bytes!("pages/little.html"),
        include_bytes!("pages/big.html"),
    ] {
        assert_eq!(read(b).extracted_text, "A😀");
    }
}
#[test]
fn decoys() {
    assert_eq!(
        read(include_bytes!("pages/decoys.html")).extracted_text,
        "€"
    );
}
#[test]
fn window() {
    let tag = b"<meta charset=latin1>";
    for end in [1024, 1025, 1050] {
        let mut b = vec![b' '; end - tag.len()];
        b.extend(tag);
        b.push(128);
        let r = extract(&b, "u", 0, L);
        if end == 1024 {
            assert_eq!(r.unwrap().extracted_text, "€")
        } else {
            assert_eq!(r.unwrap_err(), ExtractError::InvalidUtf8)
        }
    }
}
#[test]
fn labels() {
    use EncodingSource::*;
    for (b, name, source) in [
        (b"hi".as_slice(), "UTF-8", Default),
        (include_bytes!("pages/http.html"), "windows-1252", Meta),
        (include_bytes!("pages/charset.html"), "UTF-8", Meta),
        (include_bytes!("pages/template.html"), "windows-1252", Meta),
        (include_bytes!("pages/foreign.html"), "UTF-8", Meta),
        (include_bytes!("pages/little.html"), "UTF-16LE", Mark),
        (include_bytes!("pages/big.html"), "UTF-16BE", Mark),
        (include_bytes!("pages/marked.html"), "UTF-8", Mark),
    ] {
        assert_eq!(read(b).encoding, EncodingInfo { name, source });
    }
    for label in [
        "utf-7",
        "x-user-defined",
        "replacement",
        "iso-2022-kr",
        "unknown",
        "hz-gb-2312",
    ] {
        let b = format!("<meta charset={label}><meta charset=utf8>");
        assert_eq!(
            extract(b.as_bytes(), "u", 0, L).unwrap_err(),
            ExtractError::UnsupportedEncoding
        );
    }
}
#[test]
fn strict() {
    for bytes in [
        include_bytes!("pages/be.html").as_slice(),
        include_bytes!("pages/le.html"),
        include_bytes!("pages/bad-sjis.html"),
        b"\xff\xfe\x00\xd8",
    ] {
        assert_eq!(
            extract(bytes, "u", 0, L).unwrap_err(),
            ExtractError::InvalidByteSequence
        );
    }
    assert_eq!(
        extract(b"\xff\xfe\0\0", "u", 0, L).unwrap_err(),
        ExtractError::InvalidPage
    );
    assert_eq!(
        read(b"\xef\xbb\xbf\xef\xbb\xbfhi").extracted_text,
        "\u{feff}hi"
    );
}
#[test]
fn headers() {
    for (b, label) in [
        (include_bytes!("pages/little.html").as_slice(), "utf-16le"),
        (include_bytes!("pages/big.html"), "utf-16be"),
    ] {
        let doc = extract_with_charset(&b[2..], "u", 0, L, Some(label)).unwrap();
        assert_eq!(doc.extracted_text, "A😀");
        assert_eq!(doc.encoding.source, EncodingSource::Header);
        assert!(extract(&b[2..], "u", 0, L).is_err());
        assert_eq!(
            extract_with_charset(b, "u", 0, L, Some("unknown"))
                .unwrap()
                .encoding
                .source,
            EncodingSource::Mark
        );
    }
}
#[test]
fn expansion() {
    let b = include_bytes!("pages/stretch.html");
    let run = |page, attributes, depth| {
        extract_with_charset(
            b,
            "u",
            0,
            Limits {
                page,
                attributes,
                depth,
                ..L
            },
            Some("latin1"),
        )
    };
    assert_eq!(run(b.len(), 1, 3).unwrap().extracted_text, "€€");
    assert_eq!(
        run(b.len() - 1, 1, 3).unwrap_err(),
        ExtractError::PageTooLarge
    );
    assert_eq!(run(b.len(), 1, 2).unwrap_err(), ExtractError::TooDeep);
}
#[test]
fn streaming() {
    let run = |b: &[u8]| extract_with_charset(b, "u", 0, L, Some("iso-2022-jp"));
    let mut b = b"\x1b$B".to_vec();
    b.extend(b"$\"".repeat(3000));
    b.extend(b"\x1b(B");
    assert_eq!(run(&b).unwrap().extracted_text, "あ".repeat(3000));
    b.push(27);
    assert_eq!(run(&b).unwrap_err(), ExtractError::InvalidByteSequence);
    let mut tag = vec![b'a'; 4050];
    // One attribute over the limit, refused before the broken end is reached.
    tag.extend(b"<div");
    tag.extend(b" b".repeat(L.attributes + 1));
    tag.extend(b">\x1b");
    assert_eq!(run(&tag).unwrap_err(), ExtractError::TooManyAttributes);
}
#[test]
fn declarations() {
    for b in [
        b"<meta charset=''><meta charset=latin1>".as_slice(),
        b"<meta charset=latin1 charset=utf-7>",
        b"<meta content='charset=utf-7'><meta charset=latin1>",
        b"<meta http-equiv=content-type content='text/html; charset=\"latin1\"'>",
        b"<title><meta charset=latin1></title><meta charset=utf-7>",
        b"<meta charset=latin1 http-equiv=content-type content='charset=utf-7'>",
    ] {
        assert_eq!(read(b).encoding.name, "windows-1252");
    }
}
