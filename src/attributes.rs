//! Counts the attributes of a tag while its characters go to the parser.
//!
//! The parser checks each attribute of a tag against the ones before it, so a
//! tag costs the square of its number of attributes, and it reports nothing
//! until the tag ends. This reader follows the tag's states as the HTML
//! standard names them, only as far as telling where an attribute starts. It
//! decides nothing about the text: a miscount could refuse a page or let a
//! slow tag through, never change a passage.

#[derive(Clone, Copy, Default, PartialEq)]
enum State {
    /// After `<`.
    #[default]
    Open,
    /// After `</`.
    EndOpen,
    /// A comment, a declaration, or no tag at all: nothing to count.
    Other,
    TagName,
    /// Where an attribute may start: after the tag name, a value or `/`.
    Between,
    AttributeName,
    AfterName,
    BeforeValue,
    Double,
    Single,
    Unquoted,
    Closed,
}

/// The attributes started since the last `<` that could open a tag.
#[derive(Default)]
pub(crate) struct Reader {
    state: State,
    pub(crate) count: usize,
}

impl Reader {
    pub(crate) fn read(&mut self, ch: char) {
        let (next, starts) = step(self.state, ch);
        if next == State::Open {
            // The parser gave up what came before without reporting it.
            self.count = 0;
        }
        self.state = next;
        self.count += usize::from(starts);
    }
}

/// The state after `ch`, and whether `ch` starts an attribute.
fn step(state: State, ch: char) -> (State, bool) {
    use State::*;
    let space = matches!(ch, ' ' | '\t' | '\n' | '\x0c' | '\r');
    let next = match (state, ch) {
        // `<<` is a `<` of text then a tag; `</>` is dropped in silence.
        (Open | Closed, '<') => Open,
        (Open | EndOpen, '>') => Closed,
        (Closed | Other, _) => state,
        (Open, '/') => EndOpen,
        (Open | EndOpen, _) if ch.is_ascii_alphabetic() => TagName,
        (Open | EndOpen, _) => Other,
        (Double, '"') | (Single, '\'') => Between,
        (Double | Single, _) => state,
        (_, '>') => Closed,
        (BeforeValue, '"') => Double,
        (BeforeValue, '\'') => Single,
        (BeforeValue, _) if !space => Unquoted,
        (Unquoted, _) if !space => Unquoted,
        (TagName | Unquoted, _) if space => Between,
        (TagName | AttributeName | AfterName | Between, '/') => Between,
        (AttributeName | AfterName, '=') => BeforeValue,
        (AttributeName, _) if space => AfterName,
        (TagName | BeforeValue | Between | AfterName, _) if space => state,
        (TagName, _) => TagName,
        _ => AttributeName,
    };
    let started = next == AttributeName && state != AttributeName;
    (next, started)
}

#[cfg(test)]
mod tests;
