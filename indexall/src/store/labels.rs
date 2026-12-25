//! Passages that only name their page (#65, measures/relevance/PROPOSAL-65.md,
//! rule A): the page's label standing alone, and a notice that quotes it and
//! comes back on another page of the site around another label ("Watch
//! Amber", "Watch Indigo"). Short and made of the words a question about the
//! page uses, they outrank the sentence that answers. They stay searchable;
//! a search that asks for it scores them one mean passage longer.

use super::Page;
use std::collections::{HashMap, HashSet};

/// A site: scheme, host and effective port, of an HTTP(S) address only.
type Origin = (bool, String, u16);
/// The words before a label in a passage, and those after.
type Frame<'a> = (&'a [u32], &'a [u32]);

/// Per passage in reading order, whether it only names its page. `read`
/// holds each passage's words as numbers and `number` gives a text's, so
/// no passage is split into words again; `same` gives each passage the
/// first one with its text.
pub(crate) fn marked(
    pages: &[Page],
    read: &[Vec<u32>],
    number: impl Fn(&str) -> Vec<u32>,
    same: &[(u32, u32)],
) -> Vec<bool> {
    let spans = spans(pages);
    let named: Vec<Named> = (pages.iter().zip(&spans))
        .map(|(page, span)| {
            Some((
                origin(&page.url)?,
                label(page, &read[span.clone()], &number)?,
            ))
        })
        .collect();
    let around = frames(pages, read, &spans, &named);
    let mut marked = vec![false; read.len()];
    for ((page, span), name) in pages.iter().zip(&spans).zip(&named) {
        let Some((site, label)) = name else { continue };
        for (i, passage) in span.clone().zip(&page.passages) {
            let quoted = |f| {
                around
                    .get(&(site, f))
                    .is_some_and(|labels| labels.len() > 1)
            };
            let names = read[i] == *label || frame(&read[i], label).is_some_and(quoted);
            marked[i] = names && !passage.preformatted;
        }
    }
    whole_texts(marked, same)
}

/// A page's site and label, when it has both.
type Named<'a> = Option<(Origin, &'a [u32])>;

/// Each frame of a site, with the labels it was met around: a notice is
/// one whose frame was met around two labels at least.
fn frames<'a>(
    pages: &[Page],
    read: &'a [Vec<u32>],
    spans: &[std::ops::Range<usize>],
    named: &'a [Named<'a>],
) -> HashMap<(&'a Origin, Frame<'a>), HashSet<&'a [u32]>> {
    let mut around: HashMap<(&Origin, Frame), HashSet<&[u32]>> = HashMap::new();
    for ((page, span), name) in pages.iter().zip(spans).zip(named) {
        let Some((site, label)) = name else { continue };
        for (passage, words) in page.passages.iter().zip(&read[span.clone()]) {
            if let Some(frame) = frame(words, label).filter(|_| !passage.preformatted) {
                around.entry((site, frame)).or_default().insert(label);
            }
        }
    }
    around
}

/// Each page's passages, as places in reading order.
fn spans(pages: &[Page]) -> Vec<std::ops::Range<usize>> {
    let mut next = 0;
    let span = |page: &Page| {
        let start = next;
        next += page.passages.len();
        start..next
    };
    pages.iter().map(span).collect()
}

/// A text is marked only when each of its copies is: one that states
/// something somewhere (a sentence of another page, a line of a file)
/// protects them all.
fn whole_texts(mut marked: Vec<bool>, same: &[(u32, u32)]) -> Vec<bool> {
    let mut whole: Vec<bool> = vec![true; marked.len()];
    for (i, (first, _)) in same.iter().enumerate() {
        whole[*first as usize] &= marked[i];
    }
    for (i, (first, _)) in same.iter().enumerate() {
        marked[i] = whole[*first as usize];
    }
    marked
}

/// The page's label: the longest passage that is not preformatted and
/// whose words start the title, so a site's name may follow ("Amber |
/// Stones"). None when no passage does: the page marks nothing.
fn label<'a>(
    page: &Page,
    read: &'a [Vec<u32>],
    number: &impl Fn(&str) -> Vec<u32>,
) -> Option<&'a [u32]> {
    let title = number(&page.title);
    let starts = |words: &&Vec<u32>| !words.is_empty() && title.starts_with(words);
    let plain = page
        .passages
        .iter()
        .zip(read)
        .filter(|(p, _)| !p.preformatted);
    let found = plain.map(|(_, words)| words).filter(starts);
    found.max_by_key(|words| words.len()).map(Vec::as_slice)
}

/// What stands around `label` in a longer passage that says it once.
fn frame<'a>(words: &'a [u32], label: &[u32]) -> Option<Frame<'a>> {
    if words.len() <= label.len() {
        return None;
    }
    let mut places = (0..=words.len() - label.len()).filter(|&at| words[at..].starts_with(label));
    let at = places.next().filter(|_| places.next().is_none())?;
    Some((&words[..at], &words[at + label.len()..]))
}

/// The site of an HTTP(S) address; nothing for a file or any other
/// address, which has no site to compare pages on.
fn origin(url: &str) -> Option<Origin> {
    let (scheme, rest) = url.split_once("://")?;
    let secure = match scheme.to_ascii_lowercase().as_str() {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (name, port) = match host.rsplit_once(':') {
        // Not the colons of an IPv6 address, which ends on its bracket.
        Some((name, port)) if !port.ends_with(']') => (name, port.parse().ok()?),
        _ => (host, if secure { 443 } else { 80 }),
    };
    (!name.is_empty()).then(|| (secure, name.to_ascii_lowercase(), port))
}
