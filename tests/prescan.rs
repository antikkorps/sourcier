use sourcier::*;
const L: Limits = Limits {
    page: 1024,
    url: 4,
    depth: 3,
    passage: 128,
    attributes: 128,
    links: 10000,
};
fn read(b: &[u8]) -> Document {
    extract(b, "u", 0, Limits { depth: 20, ..L }).unwrap()
}
#[test]
fn comment_loop_skips_to_double_hyphen_and_close() {
    assert_eq!(
        read(include_bytes!("pages/comment-meta.html"))
            .encoding
            .source,
        EncodingSource::Default
    );
    assert_eq!(
        read(b"<!--><meta charset=latin1>").encoding.name,
        "windows-1252"
    );
}
#[test]
fn script_other_tag_then_next_byte() {
    assert_eq!(
        read(include_bytes!("pages/script-meta.html")).extracted_text,
        "€"
    );
}
#[test]
fn template_other_tag_then_next_byte() {
    assert_eq!(
        read(include_bytes!("pages/template.html")).encoding.name,
        "windows-1252"
    );
}
#[test]
fn get_xml_encoding() {
    let doc = read(include_bytes!("pages/xml.html"));
    assert_eq!(doc.extracted_text, "€");
    assert_eq!(doc.encoding.source, EncodingSource::Xml);
    for b in [
        b" <?xml encoding='latin1'?>".as_slice(),
        b"<?XML encoding='latin1'?>",
        b"<?xml encoding=latin1?>",
        b"<?xml encoding='latin1 '?>",
        b"<?xml encoding='latin1'",
    ] {
        assert_eq!(read(b).encoding.source, EncodingSource::Default);
    }
    let meta = read(b"<?xml encoding='latin1'?><meta charset=utf8>");
    assert_eq!(meta.encoding.name, "UTF-8");
    assert_eq!(meta.encoding.source, EncodingSource::Meta);
    let xml = read(b"<?xml encoding='utf-16'?>ok");
    assert_eq!(xml.extracted_text, "ok");
    assert_eq!(xml.encoding.name, "UTF-8");
    assert_eq!(xml.encoding.source, EncodingSource::Xml);
}
#[test]
fn prescan_for_utf16_xml_declarations() {
    for (b, name) in [
        (include_bytes!("pages/xml-le.html"), "UTF-16LE"),
        (include_bytes!("pages/xml-be.html"), "UTF-16BE"),
    ] {
        let doc = read(b);
        assert_eq!(doc.encoding.name, name);
        assert_eq!(doc.encoding.source, EncodingSource::Xml);
        assert_eq!(doc.extracted_text, "A");
    }
}
#[test]
fn reading_order() {
    for (b, error) in [
        (
            include_bytes!("pages/deep-sjis.html").as_slice(),
            ExtractError::TooDeep,
        ),
        (
            include_bytes!("pages/short-sjis.html"),
            ExtractError::InvalidByteSequence,
        ),
        (b"bad\xff\0", ExtractError::InvalidUtf8),
    ] {
        assert_eq!(extract(b, "u", 0, L).unwrap_err(), error);
    }
}
#[test]
fn declared_label_wins_over_valid_utf8() {
    assert_eq!(
        read("<meta charset=latin1>é".as_bytes()).extracted_text,
        "Ã©"
    );
}
