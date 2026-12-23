use crate::ExtractError;
use html5ever::{
    Attribute, QualName,
    tendril::StrTendril,
    tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink},
};
use std::{
    borrow::Cow,
    cell::{Cell, Ref, RefCell},
};

// Indices keep malformed, deeply nested documents off the call stack, even on drop.
#[derive(Default)]
pub(crate) struct Node {
    pub name: Option<QualName>,
    pub target: Option<Box<crate::links::Target>>,
    pub text: String,
    pub children: Vec<usize>,
    depth: usize,
    parent: Option<usize>,
    integration: bool,
}

pub(crate) struct Tree {
    nodes: RefCell<Vec<Node>>,
    limit: usize,
    exceeded: Cell<bool>,
}

impl Tree {
    pub fn new(limit: usize) -> Self {
        Self {
            nodes: RefCell::new(vec![Node::default()]),
            limit,
            exceeded: Cell::new(false),
        }
    }

    pub fn check_depth(&self) -> Result<(), ExtractError> {
        if self.exceeded.get() {
            Err(ExtractError::TooDeep)
        } else {
            Ok(())
        }
    }

    fn attach(&self, nodes: &mut [Node], id: usize, parent: usize) {
        nodes[id].parent = Some(parent);
        // HTML error recovery can move a whole subtree, changing descendant depths.
        let mut pending = Vec::new();
        let mut next = Some((id, nodes[parent].depth + 1));
        while let Some((i, depth)) = next {
            if nodes[i].name.is_some() {
                if depth > self.limit {
                    self.exceeded.set(true);
                    return;
                }
                nodes[i].depth = depth;
                pending.extend(nodes[i].children.iter().map(|&child| (child, depth + 1)));
            }
            next = pending.pop();
        }
    }

    fn push(&self, node: Node) -> usize {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(node);
        nodes.len() - 1
    }

    fn insert(&self, parent: usize, before: Option<usize>, child: NodeOrText<usize>) {
        if let NodeOrText::AppendNode(id) = &child {
            self.remove_from_parent(id);
        }
        let mut nodes = self.nodes.borrow_mut();
        let children = &nodes[parent].children;
        // Misplaced table content repeatedly goes before the last child.
        let pos = before
            .and_then(|s| children.iter().rposition(|&i| i == s))
            .unwrap_or(children.len());
        let id = match child {
            NodeOrText::AppendNode(id) => id,
            NodeOrText::AppendText(text) => {
                // html5ever can emit a separate token for every line ending.
                if let Some(&prev) = children[..pos].last()
                    && !nodes[prev].text.is_empty()
                {
                    nodes[prev].text.push_str(&text);
                    return;
                }
                nodes.push(Node {
                    text: text.to_string(),
                    ..Node::default()
                });
                nodes.len() - 1
            }
        };
        self.attach(&mut nodes, id, parent);
        nodes[parent].children.insert(pos, id);
    }
}

impl TreeSink for Tree {
    type Handle = usize;
    type Output = Result<Vec<Node>, ExtractError>;
    type ElemName<'a> = Ref<'a, QualName>;

    fn finish(self) -> Self::Output {
        self.check_depth()?;
        Ok(self.nodes.into_inner())
    }
    fn get_document(&self) -> usize {
        0
    }
    fn same_node(&self, x: &usize, y: &usize) -> bool {
        x == y
    }
    fn elem_name(&self, id: &usize) -> Ref<'_, QualName> {
        Ref::map(self.nodes.borrow(), |nodes| {
            // TreeSink::elem_name is only called on handles from create_element,
            // which always stores a name. Page bytes cannot supply a handle.
            nodes[*id].name.as_ref().expect("element handle")
        })
    }
    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> usize {
        self.push(Node {
            target: crate::links::target(&name, attrs),
            name: Some(name),
            integration: flags.mathml_annotation_xml_integration_point,
            ..Node::default()
        })
    }
    fn is_mathml_annotation_xml_integration_point(&self, id: &usize) -> bool {
        self.nodes.borrow()[*id].integration
    }
    fn create_comment(&self, _: StrTendril) -> usize {
        self.push(Node::default())
    }
    fn create_pi(&self, _: StrTendril, _: StrTendril) -> usize {
        self.push(Node::default())
    }
    fn get_template_contents(&self, id: &usize) -> usize {
        // Template subtrees are discarded as a unit.
        *id
    }
    fn append(&self, parent: &usize, child: NodeOrText<usize>) {
        self.insert(*parent, None, child)
    }
    fn append_before_sibling(&self, sibling: &usize, child: NodeOrText<usize>) {
        let parent = self.nodes.borrow()[*sibling].parent;
        if let Some(p) = parent {
            self.insert(p, Some(*sibling), child);
        }
    }
    fn append_based_on_parent_node(&self, id: &usize, previous: &usize, child: NodeOrText<usize>) {
        if self.nodes.borrow()[*id].parent.is_some() {
            self.append_before_sibling(id, child);
        } else {
            self.append(previous, child);
        }
    }
    fn remove_from_parent(&self, id: &usize) {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(p) = nodes[*id].parent.take() {
            nodes[p].children.retain(|i| i != id);
        }
    }
    fn reparent_children(&self, id: &usize, parent: &usize) {
        let mut nodes = self.nodes.borrow_mut();
        let children = std::mem::take(&mut nodes[*id].children);
        for &i in &children {
            self.attach(&mut nodes, i, *parent);
        }
        nodes[*parent].children.extend(children);
    }
    fn parse_error(&self, _: Cow<'static, str>) {}
    fn set_quirks_mode(&self, _: QuirksMode) {}
    fn add_attrs_if_missing(&self, _: &usize, _: Vec<Attribute>) {}
    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
}

#[test]
fn moving_an_earlier_sibling_updates_the_insertion_index() {
    use NodeOrText::AppendNode;

    // TreeSink allows an attached node here even though html5ever currently
    // detaches moved nodes before calling the sink.
    let tree = Tree::new(8);
    let root = tree.get_document();
    let [first, middle, last] = ["a", "b", "c"].map(|s| tree.create_comment(s.into()));
    for id in [first, middle, last] {
        tree.append(&root, AppendNode(id));
    }
    tree.append_before_sibling(&last, AppendNode(first));
    assert_eq!(tree.finish().unwrap()[root].children, [middle, first, last]);
}
