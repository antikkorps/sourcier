use sourcier::*;

fn parse(bytes: &[u8], depth: usize) -> Result<Document, ExtractError> {
    extract(
        bytes,
        "opaque",
        0,
        Limits {
            page: 1024,
            url: 6,
            passage: 32,
            depth,
            attributes: 1024,
            links: 10000,
        },
    )
}

#[test]
fn element_depth() {
    let page = include_bytes!("pages/depth.html");
    assert_eq!(parse(page, 4).unwrap().extracted_text, "ok\nx");
    assert_eq!(parse(page, 3).unwrap_err(), ExtractError::TooDeep);
}

#[test]
fn zero_depth() {
    assert_eq!(
        parse(include_bytes!("pages/plain.html"), 0).unwrap_err(),
        ExtractError::InvalidLimits
    );
}

#[test]
fn stops_before_invalid_tail() {
    assert_eq!(
        parse(include_bytes!("pages/deep-tail.html"), 3).unwrap_err(),
        ExtractError::TooDeep
    );
}

#[test]
fn hidden_elements_count_but_literal_markup_does_not() {
    assert_eq!(
        parse(include_bytes!("pages/literal.html"), 3)
            .unwrap()
            .extracted_text,
        "ok"
    );
    assert_eq!(
        parse(include_bytes!("pages/deep-template.html"), 4).unwrap_err(),
        ExtractError::TooDeep
    );
}
