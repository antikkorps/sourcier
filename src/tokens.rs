use crate::{
    ExtractError, Limits,
    attributes::Reader,
    tree::{Node, Tree},
};
use html5ever::{
    TokenizerResult,
    tokenizer::{BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts},
    tree_builder::{TreeBuilder, TreeSink},
};
use std::cell::Cell;

// The tree builder may discard a stray end tag without notifying TreeSink.
struct Monitor {
    builder: TreeBuilder<usize, Tree>,
    text: Cell<bool>,
    complete: Cell<bool>,
}

impl TokenSink for Monitor {
    type Handle = usize;

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<usize> {
        match token {
            Token::TagToken(_) | Token::CommentToken(_) | Token::DoctypeToken(_) => {
                self.complete.set(true)
            }
            Token::CharacterTokens(_) => self.text.set(true),
            _ => {}
        }
        self.builder.process_token(token, line)
    }
    fn end(&self) {
        self.builder.end()
    }
    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.builder
            .adjusted_current_node_present_but_not_in_html_namespace()
    }
}

// Batch ordinary text. While markup is possible, advance just one scalar so
// each attribute is counted as it starts, before the parser pays for it.
fn piece(bytes: &[u8], pending: usize) -> Result<&str, ExtractError> {
    let len = if pending == 0 && bytes[0] != b'<' {
        bytes.iter().position(|&b| b == b'<').unwrap_or(bytes.len())
    } else {
        match bytes[0] {
            0..=127 => 1,
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return Err(ExtractError::InvalidUtf8),
        }
    };
    let part = &bytes[..len.min(bytes.len())];
    crate::input::valid_text(part)
}

fn feed(
    parser: &Tokenizer<Monitor>,
    queue: &BufferQueue,
    part: &str,
    pending: usize,
) -> Result<usize, ExtractError> {
    queue.push_back(part.into());
    while !matches!(parser.feed(queue), TokenizerResult::Done) {}
    let sink = &parser.sink;
    sink.builder.sink.check_depth()?;
    let text = sink.text.take();
    let complete = sink.complete.take();
    if text || (pending == 0 && part != "<") {
        // A '<' can flush earlier text and begin the next tag in the same step.
        return Ok(usize::from(part == "<"));
    }
    Ok(if complete { 0 } else { pending + part.len() })
}

/// The reader of the tag being fed, after `part`: a new one at the `<` that
/// opens markup, none once the parser has reported the tag or text.
fn follow(reader: Option<Reader>, part: &str, was: usize, pending: usize) -> Option<Reader> {
    match (was, pending) {
        (_, 0) => None,
        (0, _) => Some(Reader::default()),
        _ => reader.map(|mut r| {
            part.chars().for_each(|ch| r.read(ch));
            r
        }),
    }
}

fn tokenizer(depth: usize) -> Tokenizer<Monitor> {
    let monitor = Monitor {
        builder: TreeBuilder::new(Tree::new(depth), Default::default()),
        text: Cell::new(false),
        complete: Cell::new(false),
    };
    let opts = TokenizerOpts {
        discard_bom: false,
        ..Default::default()
    };
    Tokenizer::new(monitor, opts)
}

pub fn parse(
    bytes: &[u8],
    limits: Limits,
    codec: &'static encoding_rs::Encoding,
) -> Result<Vec<Node>, ExtractError> {
    let parser = tokenizer(limits.depth);
    let queue = BufferQueue::default();
    let (mut pending, mut reader) = (0, None);
    crate::encoding::decode(bytes, codec, |mut bytes| {
        while !bytes.is_empty() {
            let part = piece(bytes, pending)?;
            let was = pending;
            pending = feed(&parser, &queue, part, was)?;
            reader = follow(reader.take(), part, was, pending);
            if reader.as_ref().is_some_and(|r| r.count > limits.attributes) {
                return Err(ExtractError::TooManyAttributes);
            }
            bytes = &bytes[part.len()..];
        }
        Ok(())
    })?;
    parser.end();
    parser.sink.builder.sink.finish()
}

#[test]
fn line_ends_cost_one_text_node_like_letters() {
    let count = |tag: &str, ch: &str| {
        let html = format!("<{tag}>{}", ch.repeat(4096));
        let limits = Limits {
            page: html.len(),
            url: 64,
            passage: 256,
            depth: 64,
            attributes: 1024,
            links: 100,
        };
        let nodes = parse(html.as_bytes(), limits, encoding_rs::UTF_8).unwrap();
        nodes.iter().filter(|n| !n.text.is_empty()).count()
    };
    assert_eq!(count("table", "&amp;"), 1);
    for tag in ["pre", "body", "head", "table"] {
        let letters = count(tag, "x");
        assert_eq!(letters, 1);
        for ch in ["\n", "\r"] {
            assert_eq!(count(tag, ch), letters, "{tag} {ch:?}");
        }
    }
}
