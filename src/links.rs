use crate::{ExtractError, Limits, Link, text::EXCLUDED, tree::Node};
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

enum Visit {
    Enter(usize),
    Close(usize),
}

// Normalization changes only whitespace. Match the remaining characters in one
// forward pass, even when the same label occurs thousands of times.
fn spans<'a>(nodes: &'a [Node], text: &str, limit: usize) -> Result<Vec<Span<'a>>, ExtractError> {
    let Some(root) = nodes.iter().position(|n| n.tag() == "body") else {
        return Ok(vec![]);
    };
    let mut stack = vec![Visit::Enter(root)];
    let mut chars = text
        .char_indices()
        .filter(|(_, c)| !c.is_whitespace())
        .peekable();
    let mut end = 0;
    let mut found: Vec<Span> = vec![];
    while let Some(event) = stack.pop() {
        let i = match event {
            Visit::Close(index) => {
                if end <= found[index].start {
                    found.pop();
                } else {
                    found[index].end = end;
                }
                continue;
            }
            Visit::Enter(i) => i,
        };
        let node = &nodes[i];
        if EXCLUDED.contains(&node.tag()) {
            continue;
        }
        if node.tag() == "a"
            && let Some(target) = node.target.as_deref()
        {
            stack.push(Visit::Close(found.len()));
            let start = chars.peek().map_or(text.len(), |(i, _)| *i);
            found.push(Span {
                target,
                start,
                end: 0,
            });
        }
        for _ in node.text.chars().filter(|c| !c.is_whitespace()) {
            if found.len() > limit {
                return Err(ExtractError::TooManyLinks);
            }
            if let Some((pos, c)) = chars.next() {
                end = pos + c.len_utf8();
            }
        }
        stack.extend(node.children.iter().rev().copied().map(Visit::Enter));
    }
    Ok(found)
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
    let mut links = vec![];
    let mut skipped = 0;
    for Span { target, start, end } in anchors {
        let Some(url) = resolve(base.as_ref().or(page.as_ref()), &target.href, codec) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || page.as_ref() == Some(&url)
        {
            continue;
        }
        if url.as_str().len() > limits.url {
            skipped += 1;
            continue;
        }
        links.push(Link {
            url: url.into(),
            start,
            end,
            text: text[start..end].into(),
            nofollow: target.nofollow,
        });
    }
    Ok((links, skipped))
}
