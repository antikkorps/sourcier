use super::Reader;
use html5ever::tokenizer::{
    BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use std::cell::RefCell;

fn count(tag: &str) -> usize {
    let mut reader = Reader::default();
    tag.chars().skip(1).for_each(|ch| reader.read(ch));
    reader.count
}

#[test]
fn an_attribute_starts_after_the_name_a_value_or_a_slash() {
    assert_eq!(count("<p>"), 0);
    assert_eq!(count("<p a>"), 1);
    assert_eq!(count("<p a b=1 c='2' d=\"3\">"), 4);
    assert_eq!(count("<p a=\"1\"b='2'c>"), 3);
    assert_eq!(count("<br/a/b/>"), 2);
    assert_eq!(count("</p a b>"), 2);
}

#[test]
fn what_a_value_holds_starts_nothing() {
    assert_eq!(count("<path d=\"M 0 0 L 1 1 > / = ' x\">"), 1);
    assert_eq!(count("<p a='b c \" d > e'>"), 1);
    assert_eq!(count("<p a=b\"c'd/e f>"), 2);
}

#[test]
fn a_quote_opens_a_value_only_after_the_equals_sign() {
    // In a name or an unquoted value a quote is a character like another:
    // read as an opening quote, it would hide every attribute after it.
    assert_eq!(count("<p a\" b c>"), 3);
    assert_eq!(count("<p a==\" b c>"), 3);
    assert_eq!(count("<p a = \"b c\" d>"), 2);
    assert_eq!(count("<p =a b>"), 2);
}

#[test]
fn a_comment_or_a_declaration_has_no_attribute() {
    assert_eq!(count("<!-- a b c -->"), 0);
    assert_eq!(count("<!doctype html a b>"), 0);
    assert_eq!(count("<?a b c>"), 0);
    assert_eq!(count("< a b c>"), 0);
}

#[test]
fn nothing_counts_after_the_tag_ends() {
    assert_eq!(count("<p a>b c d"), 1);
}

#[test]
fn a_less_than_sign_where_no_tag_is_open_starts_the_count_again() {
    assert_eq!(count("<<p a b>"), 2);
    assert_eq!(count("</><p a b>"), 2);
    assert_eq!(count("<p a b c></><p d>"), 1);
    assert_eq!(count("<p a<b c>"), 2);
    assert_eq!(count("<!-- <p a b>"), 0);
}

/// The attributes the parser itself finds on each tag of `html`.
struct Tags(RefCell<Vec<usize>>);

impl TokenSink for Tags {
    type Handle = ();
    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        if let Token::TagToken(tag) = token {
            self.0.borrow_mut().push(tag.attrs.len());
        }
        TokenSinkResult::Continue
    }
}

fn parsed(html: &str) -> Vec<usize> {
    let parser = Tokenizer::new(Tags(RefCell::default()), TokenizerOpts::default());
    let queue = BufferQueue::default();
    queue.push_back(html.into());
    let _ = parser.feed(&queue);
    parser.end();
    parser.sink.0.take()
}

// `#` becomes the serial: a word inside a value is a name when the
// quotes around it are read as characters.
const VALUES: [&str; 12] = [
    "",
    "=v#",
    "=\"v w#\"",
    "='v w#'",
    "= x#",
    "=\"a>b\"",
    "='a\"b'",
    "=a\"b#",
    "==x#",
    "=",
    "= 'q#' ",
    "=a'b#",
];

/// A tag written from pieces drawn by a fixed sequence: names never repeat,
/// since the parser drops an attribute named twice and the reader, which
/// compares no names, counts it.
fn drawn(seed: &mut u64, serial: &mut usize) -> String {
    const JOINS: [&str; 10] = [" ", "", "/", "\t", "\n ", " / ", "  ", "\r", "\r\n", "\x0c"];
    let mut draw = |n: usize| {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as usize % n
    };
    let mut tag = String::from(if draw(8) == 0 { "</p" } else { "<p" });
    for _ in 0..draw(9) {
        *serial += 1;
        tag += JOINS[draw(JOINS.len())];
        tag += &format!("n{serial}");
        tag += &VALUES[draw(VALUES.len())].replace('#', &serial.to_string());
    }
    tag + JOINS[draw(JOINS.len())] + ">"
}

#[test]
fn the_count_is_the_parsers_on_drawn_tags() {
    let (mut seed, mut serial) = (7, 0);
    for _ in 0..5000 {
        let tag = drawn(&mut seed, &mut serial);
        if let Some(&attributes) = parsed(&tag).first() {
            assert_eq!(count(&tag), attributes, "{tag:?}");
        }
    }
}

fn refused(page: &str, attributes: usize) -> bool {
    let limits = crate::Limits {
        attributes,
        links: 10000,
        depth: 64,
        page: 1 << 20,
        url: 6,
        passage: 64,
    };
    let read = crate::tokens::parse(page.as_bytes(), limits, encoding_rs::UTF_8);
    matches!(read, Err(crate::ExtractError::TooManyAttributes))
}

/// Whole pages through the code that feeds the reader: what stands before a
/// tag must not hide it, and the limit falls where the parser counts.
#[test]
fn a_page_is_refused_exactly_over_its_largest_tag() {
    const BEFORE: [&str; 14] = [
        "", "<", "</>", "<3", "x", "<!>", "< ", "<<", "</></>", "\r", "<!--c-->", "</ >", "</",
        "<!--",
    ];
    let (mut seed, mut serial) = (11, 0);
    for _ in 0..2000 {
        let mut page = String::new();
        for _ in 0..3 {
            page += BEFORE[(seed >> 40) as usize % BEFORE.len()];
            page += &drawn(&mut seed, &mut serial);
        }
        let most = parsed(&page).into_iter().max().unwrap_or(0);
        assert!(!refused(&page, most.max(1)), "{page:?} holds {most}");
        assert!(
            most < 2 || refused(&page, most - 1),
            "{page:?} holds {most}"
        );
    }
}
