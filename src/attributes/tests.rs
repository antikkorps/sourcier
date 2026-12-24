use super::Reader;
use html5ever::tokenizer::{
    BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use std::cell::Cell;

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

/// The attributes the parser itself finds on the first tag of `html`.
struct First(Cell<Option<usize>>);

impl TokenSink for First {
    type Handle = ();
    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        if let Token::TagToken(tag) = token
            && self.0.get().is_none()
        {
            self.0.set(Some(tag.attrs.len()));
        }
        TokenSinkResult::Continue
    }
}

fn parsed(html: &str) -> Option<usize> {
    let parser = Tokenizer::new(First(Cell::new(None)), TokenizerOpts::default());
    let queue = BufferQueue::default();
    queue.push_back(html.into());
    let _ = parser.feed(&queue);
    parser.end();
    parser.sink.0.get()
}

/// A tag written from pieces drawn by a fixed sequence: names never repeat,
/// since the parser drops an attribute named twice after paying for it.
fn drawn(seed: &mut u64, serial: &mut usize) -> String {
    const JOINS: [&str; 7] = [" ", "", "/", "\t", "\n ", " / ", "  "];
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
        if let Some(attributes) = parsed(&tag) {
            assert_eq!(count(&tag), attributes, "{tag:?}");
        }
    }
}
