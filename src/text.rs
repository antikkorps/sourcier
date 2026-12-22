use crate::tree::Node;

const EXCLUDED: &[&str] = &[
    "head", "script", "style", "noscript", "template", "title", "svg", "math", "iframe", "object",
    "canvas", "audio", "video", "button", "select", "datalist", "textarea",
];
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "caption",
    "dd",
    "details",
    "dialog",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];

impl Node {
    fn tag(&self) -> &str {
        self.name.as_ref().map_or("", |name| name.local.as_ref())
    }
}

fn flush(block: &mut String, blocks: &mut Vec<String>) {
    let text = block.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        blocks.push(text);
    }
    block.clear();
}

pub fn body(nodes: &[Node]) -> String {
    let Some(root) = nodes.iter().position(|n| n.tag() == "body") else {
        return String::new();
    };
    let mut stack = vec![Some(root)];
    let mut blocks = Vec::new();
    let mut block = String::new();
    while let Some(next) = stack.pop() {
        let Some(id) = next else {
            flush(&mut block, &mut blocks);
            continue;
        };
        let node = &nodes[id];
        match node.tag() {
            tag if EXCLUDED.contains(&tag) => continue,
            "br" => block.push(' '),
            tag if BLOCKS.contains(&tag) => {
                flush(&mut block, &mut blocks);
                stack.push(None);
            }
            _ => block.push_str(&node.text),
        }
        stack.extend(node.children.iter().rev().copied().map(Some));
    }
    flush(&mut block, &mut blocks);
    blocks.join("\n")
}

pub fn title(nodes: &[Node]) -> String {
    let Some(head) = nodes.iter().find(|n| n.tag() == "head") else {
        return String::new();
    };
    let Some(title) = head
        .children
        .iter()
        .map(|&i| &nodes[i])
        .find(|n| n.tag() == "title")
    else {
        return String::new();
    };
    let raw: String = title
        .children
        .iter()
        .map(|&i| nodes[i].text.as_str())
        .collect();
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}
