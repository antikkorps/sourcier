use crate::fold::fold;

/// Whether a letter and its accented forms are one letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accents {
    #[default]
    Fold,
    Keep,
}

/// A combining mark: it belongs to the character before it.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36F}').contains(&c)
}

/// Adds one lower-case character to a word, by the accent rule.
fn push(word: &mut String, c: char, accents: Accents) {
    if accents == Accents::Keep {
        return word.push(c);
    }
    if is_mark(c) {
        // Dropped after a Latin letter only: nothing outside Latin is folded.
        if !word.ends_with(|last: char| last.is_ascii_lowercase()) {
            word.push(c);
        }
        return;
    }
    match fold(c) {
        Some(base) => word.push_str(base),
        None => word.push(c),
    }
}

/// The words of a text, in order (docs/SPEC.md, "A word").
pub fn words(text: &str, accents: Accents) -> Vec<String> {
    let (mut out, mut word) = (Vec::new(), String::new());
    for c in text.chars() {
        if c.is_alphanumeric() {
            c.to_lowercase()
                .for_each(|lower| push(&mut word, lower, accents));
        } else if is_mark(c) && !word.is_empty() {
            push(&mut word, c, accents);
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}
