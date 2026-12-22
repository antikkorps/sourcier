use crate::{ExtractError, Limits, Link, LinkLimit, text::EXCLUDED, tree::Node};
use encoding_rs::Encoding;
use html5ever::{Attribute, QualName, ns};
use url::Url;

pub(crate) struct Target {
    href: String,
    nofollow: bool,
}

pub(crate) fn target(name: &QualName, attrs: Vec<Attribute>) -> Option<Box<Target>> {
    if name.ns != ns!(html) || !matches!(name.local.as_ref(), "base" | "a") {
        return None;
    }
    let mut href = None;
    let mut nofollow = false;
    for attr in attrs {
        match attr.name.local.as_ref() {
            "href" => href = Some(attr.value.to_string()),
            "rel" => {
                nofollow = attr.value.split_ascii_whitespace().any(|token| {
                    ["nofollow", "ugc", "sponsored"]
                        .iter()
                        .any(|s| token.eq_ignore_ascii_case(s))
                })
            }
            _ => {}
        }
    }
    Some(Box::new(Target {
        href: href?,
        nofollow,
    }))
}

fn first_base(nodes: &[Node]) -> Option<&str> {
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        let n = &nodes[i];
        if n.tag() == "base"
            && let Some(t) = &n.target
        {
            return Some(&t.href);
        }
        // The sink stores template contents as children, outside the document in HTML.
        if n.tag() != "template" {
            stack.extend(n.children.iter().rev().copied());
        }
    }
    None
}

fn resolve(base: Option<&Url>, href: &str, codec: &'static Encoding) -> Option<Url> {
    Url::options()
        .base_url(base)
        .encoding_override(Some(&|s| codec.encode(s).0))
        .parse(href)
        .ok()
        .map(|mut u| {
            u.set_fragment(None);
            u
        })
}

struct Span<'a> {
    target: &'a Target,
    start: usize,
    end: usize,
}

enum Event<'a> {
    Open(&'a Target),
    Close,
    Text(usize),
}

fn events(nodes: &[Node]) -> impl Iterator<Item = Event<'_>> {
    let mut stack = Vec::new();
    if let Some(root) = nodes.iter().find(|n| n.tag() == "body") {
        stack.push(Some(root));
    }
    std::iter::from_fn(move || {
        loop {
            let Some(node) = stack.pop()? else {
                return Some(Event::Close);
            };
            if EXCLUDED.contains(&node.tag()) {
                continue;
            }
            let anchor = node.target.as_deref().filter(|_| node.tag() == "a");
            if anchor.is_some() {
                stack.push(None)
            }
            stack.extend(node.children.iter().rev().map(|&i| Some(&nodes[i])));
            if let Some(target) = anchor {
                return Some(Event::Open(target));
            }
            let count = node.text.chars().filter(|c| !c.is_whitespace()).count();
            if count > 0 {
                return Some(Event::Text(count));
            }
        }
    })
}

fn close(found: &mut Vec<Span>, index: usize, end: usize) {
    // An empty anchor can have no text-bearing descendants.
    if end <= found[index].start {
        found.pop();
    } else {
        found[index].end = end;
    }
}

// Normalization changes only whitespace. Match the remaining characters in one
// forward pass, even when the same label occurs thousands of times.
fn spans<'a>(nodes: &'a [Node], text: &str, limit: usize) -> Result<Vec<Span<'a>>, ExtractError> {
    let visible = text.char_indices().filter(|(_, c)| !c.is_whitespace());
    let mut chars = visible.peekable();
    let mut end = 0;
    let mut found: Vec<Span> = vec![];
    let mut open = vec![];
    for event in events(nodes) {
        match event {
            Event::Open(target) => {
                let start = chars.peek().map_or(text.len(), |(i, _)| *i);
                open.push(found.len());
                let end = 0;
                found.push(Span { target, start, end });
            }
            Event::Close => {
                let index = open.pop().expect("paired tree events");
                close(&mut found, index, end);
            }
            Event::Text(count) => {
                if found.len() > limit {
                    return Err(ExtractError::TooManyLinks(LinkLimit::Count));
                }
                if let Some((pos, c)) = chars.nth(count - 1) {
                    end = pos + c.len_utf8();
                }
            }
        }
    }
    Ok(found)
}

fn eligible(url: &Url, page: Option<&Url>) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && page != Some(url)
}

pub(crate) fn read(
    nodes: &[Node],
    text: &str,
    source: &str,
    limits: Limits,
    codec: &'static Encoding,
) -> Result<(Vec<Link>, usize), ExtractError> {
    let anchors = spans(nodes, text, limits.links)?;
    if anchors.is_empty() {
        return Ok((vec![], 0));
    }
    let page = resolve(None, source, encoding_rs::UTF_8);
    let base = first_base(nodes)
        .and_then(|s| resolve(page.as_ref(), s, codec))
        .filter(|u| !matches!(u.scheme(), "javascript" | "data"));
    let reference = base.as_ref().or(page.as_ref());
    let resolved = anchors.into_iter().filter_map(|span| {
        let url = resolve(reference, &span.target.href, codec)?;
        eligible(&url, page.as_ref()).then_some((span, url))
    });
    collect(resolved, text, limits)
}

fn collect<'a>(
    resolved: impl Iterator<Item = (Span<'a>, Url)>,
    text: &str,
    limits: Limits,
) -> Result<(Vec<Link>, usize), ExtractError> {
    let mut links = vec![];
    let mut skipped = 0;
    let mut remaining = limits.page;
    for (span, url) in resolved {
        if url.as_str().len() > limits.url {
            skipped += 1;
        } else {
            remaining = remaining
                .checked_sub(url.as_str().len())
                .ok_or(ExtractError::TooManyLinks(LinkLimit::UrlBytes))?;
            links.push(span.link(&url, text));
        }
    }
    Ok((links, skipped))
}

impl Span<'_> {
    fn link(self, url: &Url, text: &str) -> Link {
        let Self { target, start, end } = self;
        Link {
            // Discard spare capacity from a long base or removed fragment.
            url: url.as_str().to_owned(),
            start,
            end,
            text: text[start..end].into(),
            nofollow: target.nofollow,
        }
    }
}

#[cfg(test)]
mod tests;
