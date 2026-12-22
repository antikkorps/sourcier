use crate::{
    ExtractError, Limits,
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
// neither a quoted '>' nor a very long tag can bypass the byte budget.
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
    if part.contains(&0) {
        return Err(ExtractError::InvalidPage);
    }
    str::from_utf8(part).map_err(|_| ExtractError::InvalidUtf8)
}

fn feed(
    parser: &Tokenizer<Monitor>,
    queue: &BufferQueue,
    part: &str,
    pending: usize,
    limit: usize,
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
    let count = pending + part.len();
    if count > limit {
        return Err(ExtractError::TagTooLong);
    }
    Ok(if complete { 0 } else { count })
}

pub fn parse(mut bytes: &[u8], limits: Limits) -> Result<Vec<Node>, ExtractError> {
    if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        return Err(ExtractError::UnsupportedEncoding);
    }
    // The tokenizer's BOM option applies on each feed. Only strip at byte zero.
    bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let monitor = Monitor {
        builder: TreeBuilder::new(Tree::new(limits.depth), Default::default()),
        text: Cell::new(false),
        complete: Cell::new(false),
    };
    let parser = Tokenizer::new(
        monitor,
        TokenizerOpts {
            discard_bom: false,
            ..Default::default()
        },
    );
    let queue = BufferQueue::default();
    let mut pending = 0;
    while !bytes.is_empty() {
        let part = piece(bytes, pending)?;
        pending = feed(&parser, &queue, part, pending, limits.tag)?;
        bytes = &bytes[part.len()..];
    }
    parser.end();
    parser.sink.builder.sink.finish()
}
