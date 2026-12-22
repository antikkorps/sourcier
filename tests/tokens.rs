use sourcier::*;

fn parse(page: &[u8], tag: usize) -> Result<Document, ExtractError> {
    extract(
        page,
        "source",
        0,
        Limits {
            tag,
            links: 10000,
            depth: 64,
            page: 1024,
            url: 6,
            passage: 64,
        },
    )
}

#[test]
fn quoted_delimiters() {
    let page = include_bytes!("pages/quoted.html");
    let size = page.len() - 2;
    assert_eq!(parse(page, size).unwrap().extracted_text, "ok");
    assert_eq!(parse(page, size - 1).unwrap_err(), ExtractError::TagTooLong);
}

#[test]
fn comments() {
    let page = include_bytes!("pages/comment.html");
    assert_eq!(parse(page, 10).unwrap().extracted_text, "ok");
    assert_eq!(parse(page, 9).unwrap_err(), ExtractError::TagTooLong);
}

#[test]
fn ignored_end_tags() {
    let page = include_bytes!("pages/strays.html");
    assert_eq!(parse(page, 8).unwrap().extracted_text, "ok");
    assert_eq!(parse(page, 7).unwrap_err(), ExtractError::TagTooLong);
}

#[test]
fn long_text() {
    let page = include_bytes!("pages/long-text.html");
    assert_eq!(parse(page, 1).unwrap().extracted_text.as_bytes(), page);
    assert_eq!(parse(page, 0).unwrap_err(), ExtractError::InvalidLimits);
}

#[test]
fn oversized_before_invalid_tail() {
    assert_eq!(
        parse(include_bytes!("pages/attribute-tail.html"), 12).unwrap_err(),
        ExtractError::TagTooLong
    );
}
