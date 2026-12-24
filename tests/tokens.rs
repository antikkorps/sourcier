use sourcier::*;

fn parse(page: &[u8], attributes: usize) -> Result<Document, ExtractError> {
    extract(
        page,
        "source",
        0,
        Limits {
            attributes,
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
    // Three attributes, each value a quoted '>' or a letter.
    let page = include_bytes!("pages/quoted.html");
    assert_eq!(parse(page, 3).unwrap().extracted_text, "ok");
    assert_eq!(parse(page, 2).unwrap_err(), ExtractError::TooManyAttributes);
}

#[test]
fn a_stray_less_than_sign_or_empty_end_tag_hides_no_tag() {
    // The parser reads the first of these as text and drops the second
    // without a word: the tag that follows is counted from its own `<`.
    for page in [
        "<<p a b>ok",
        "x<<p a b>ok",
        "</><p a b>ok",
        "</></><p a b>ok",
    ] {
        let read = parse(page.as_bytes(), 1);
        assert_eq!(read.unwrap_err(), ExtractError::TooManyAttributes, "{page}");
        assert!(parse(page.as_bytes(), 2).is_ok(), "{page}");
    }
}

#[test]
fn every_line_end_and_form_feed_separates_attributes() {
    for page in [
        "<p a\rb>ok",
        "<p a\r\nb>ok",
        "<p a\x0cb>ok",
        "<p a='1'\rb>ok",
    ] {
        let read = parse(page.as_bytes(), 1);
        assert_eq!(
            read.unwrap_err(),
            ExtractError::TooManyAttributes,
            "{page:?}"
        );
    }
    assert_eq!(parse(b"<p a=\"x\"\r\n>ok", 1).unwrap().extracted_text, "ok");
    assert_eq!(parse(b"<p a=\r\"x y\">ok", 1).unwrap().extracted_text, "ok");
}

#[test]
fn an_end_tag_is_counted_like_a_start_tag() {
    // The parser pays for an end tag's attributes before dropping them.
    let read = parse(b"<p>ok</p a b>", 1);
    assert_eq!(read.unwrap_err(), ExtractError::TooManyAttributes);
    assert_eq!(parse(b"<p>ok</p a b>", 2).unwrap().extracted_text, "ok");
}

#[test]
fn comments_and_bare_end_tags_start_no_attribute() {
    for page in [
        &include_bytes!("pages/comment.html")[..],
        include_bytes!("pages/strays.html"),
    ] {
        assert_eq!(parse(page, 1).unwrap().extracted_text, "ok");
    }
}

fn wide(page: String, attributes: usize) -> Result<Document, ExtractError> {
    let limits = Limits {
        attributes,
        links: 10000,
        depth: 64,
        page: page.len(),
        url: 6,
        passage: 64,
    };
    extract(page.as_bytes(), "source", 0, limits)
}

#[test]
fn a_long_value_is_one_attribute() {
    // A drawing or a form's state: long, full of spaces and signs, no text.
    let value = "M 0 0 L 1 1 > / = ' ".repeat(4000);
    let page = format!("<p><svg><path d=\"{value}\"></path></svg>ok</p>");
    assert_eq!(wide(page, 1).unwrap().extracted_text, "ok");
}

#[test]
fn a_long_comment_is_read_through() {
    let page = format!("<p>a</p><!-- {} --><p>b</p>", "x y ".repeat(20000));
    assert_eq!(wide(page, 1).unwrap().extracted_text, "a\nb");
    // What would start or quote an attribute in a tag does nothing here.
    let page = format!("<p>a</p><!-- {} --><p>b</p>", "x=1 y='2 \"z ".repeat(2000));
    assert_eq!(wide(page, 1).unwrap().extracted_text, "a\nb");
}

#[test]
fn an_unescaped_less_than_sign_before_a_letter_opens_a_tag_in_prose() {
    // The standard reads `<b` as a tag: the words up to the next `>` are its
    // attributes, lost to the text under the limit and refused over it.
    let prose = |n: usize| format!("<p>if a<b then{}</p>", " w".repeat(n));
    // `then`, the words, and the `p` of the end tag that closes it.
    assert_eq!(wide(prose(2), 4).unwrap().extracted_text, "if a");
    let read = wide(prose(3), 4);
    assert_eq!(read.unwrap_err(), ExtractError::TooManyAttributes);
    let spaced = format!("<p>if a < b then{}</p>", " w".repeat(3));
    assert!(wide(spaced, 1).unwrap().extracted_text.ends_with("w w w"));
}

#[test]
fn a_tag_is_refused_at_the_attribute_over_the_limit() {
    let tag = |n: usize| {
        let names: String = (0..n).map(|i| format!(" a{i}")).collect();
        format!("<p{names}>ok")
    };
    assert_eq!(wide(tag(40), 40).unwrap().extracted_text, "ok");
    assert_eq!(
        wide(tag(41), 40).unwrap_err(),
        ExtractError::TooManyAttributes
    );
}

#[test]
fn a_less_than_sign_in_a_script_opens_no_tag() {
    // Code between `<` and the next `>` is words and spaces, not attributes.
    let code = "if (a<b) { c = d + e; f = g; h = i; j = k; } l = m>n;";
    let page = format!("<p>ok</p><script>{code}</script>");
    assert_eq!(wide(page, 2).unwrap().extracted_text, "ok");
    // The same characters in the body do open a tag, `b)`, and are counted.
    assert_eq!(
        wide(format!("<p>ok</p>{code}"), 2).unwrap_err(),
        ExtractError::TooManyAttributes
    );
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
        ExtractError::TooManyAttributes
    );
}
