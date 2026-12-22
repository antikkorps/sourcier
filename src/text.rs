use crate::tree::Node;

pub(crate) const EXCLUDED: &[&str] = &[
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
    pub(crate) fn tag(&self) -> &str {
        self.name.as_ref().map_or("", |name| name.local.as_ref())
    }
}

pub struct Block {
    pub range: std::ops::Range<usize>,
    pub preformatted: bool,
}

#[derive(Default)]
pub struct Body {
    pub text: String,
    pub blocks: Vec<Block>,
}

#[derive(Default)]
struct Walker {
    body: Body,
    raw: String,
    pre_depth: usize,
    boundary: Option<usize>,
}

impl Walker {
    fn flush(&mut self) {
        let preformatted = self.pre_depth > 0;
        let text = if preformatted {
            clean_pre(&self.raw)
        } else {
            self.raw.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        self.raw.clear();
        self.boundary = None;
        if text.is_empty() {
            return;
        }
        if !self.body.text.is_empty() {
            self.body.text.push('\n');
        }
        let start = self.body.text.len();
        self.body.text.push_str(&text);
        self.body.blocks.push(Block {
            range: start..self.body.text.len(),
            preformatted,
        });
    }

    fn enter(&mut self, tag: &str) {
        if self.pre_depth > 0 {
            self.pre_depth += 1;
            self.boundary = Some(self.raw.len());
        } else {
            self.flush();
            self.pre_depth = usize::from(tag == "pre");
        }
    }

    fn leave(&mut self) {
        if self.pre_depth > 1 {
            self.pre_depth -= 1;
            self.boundary = Some(self.raw.len());
        } else {
            self.flush();
            self.pre_depth = 0;
        }
    }

    fn append(&mut self, text: &str) {
        // Whitespace before an explicit break can span several inline elements.
        if let Some(at) = self.boundary {
            let next = text.trim_start_matches([' ', '\t']);
            if !next.is_empty() {
                if !self.raw[..at].ends_with(['\n', '\r']) && !next.starts_with(['\n', '\r']) {
                    self.raw.insert(at, '\n');
                }
                self.boundary = None;
            }
        }
        self.raw.push_str(text);
    }
}

fn clean_pre(raw: &str) -> String {
    let mut text = String::new();
    // HTML normalizes source line ends before resolving character references.
    for line in raw.lines().flat_map(|line| line.split('\r')) {
        text.push_str(line.trim_end_matches([' ', '\t']));
        text.push('\n');
    }
    text.trim_matches('\n').to_owned()
}

pub fn body(nodes: &[Node]) -> Body {
    let Some(root) = nodes.iter().position(|n| n.tag() == "body") else {
        return Body::default();
    };
    let mut stack = vec![Some(root)];
    let mut walk = Walker::default();
    while let Some(next) = stack.pop() {
        let Some(id) = next else {
            walk.leave();
            continue;
        };
        let node = &nodes[id];
        match node.tag() {
            tag if EXCLUDED.contains(&tag) => continue,
            "br" => walk.append("\n"),
            tag if BLOCKS.contains(&tag) => {
                walk.enter(tag);
                stack.push(None);
            }
            _ => walk.append(&node.text),
        }
        stack.extend(node.children.iter().rev().copied().map(Some));
    }
    walk.flush();
    walk.body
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
