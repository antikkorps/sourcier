use html5ever::{
    Attribute, QualName,
    tendril::StrTendril,
    tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink},
};
use std::{
    borrow::Cow,
    cell::{Ref, RefCell},
};

// Indices keep malformed, deeply nested documents off the call stack, even on drop.
#[derive(Default)]
pub(crate) struct Node {
    pub name: Option<QualName>,
    pub text: String,
    pub children: Vec<usize>,
    parent: Option<usize>,
    integration: bool,
    pub unsupported: bool,
}

pub(crate) struct Tree(RefCell<Vec<Node>>);

impl Tree {
    pub fn new() -> Self {
        Self(RefCell::new(vec![Node::default()]))
    }

    fn push(&self, node: Node) -> usize {
        let mut nodes = self.0.borrow_mut();
        nodes.push(node);
        nodes.len() - 1
    }

    fn insert(&self, parent: usize, before: Option<usize>, child: NodeOrText<usize>) {
        let id = match child {
            NodeOrText::AppendNode(id) => {
                self.remove_from_parent(&id);
                id
            }
            NodeOrText::AppendText(text) => self.push(Node {
                text: text.to_string(),
                ..Node::default()
            }),
        };
        let mut nodes = self.0.borrow_mut();
        nodes[id].parent = Some(parent);
        let children = &mut nodes[parent].children;
        if let Some(pos) = before.and_then(|s| children.iter().position(|&i| i == s)) {
            children.insert(pos, id);
        } else {
            children.push(id);
        }
    }
}

impl TreeSink for Tree {
    type Handle = usize;
    type Output = Vec<Node>;
    type ElemName<'a> = Ref<'a, QualName>;

    fn finish(self) -> Vec<Node> {
        self.0.into_inner()
    }
    fn get_document(&self) -> usize {
        0
    }
    fn same_node(&self, x: &usize, y: &usize) -> bool {
        x == y
    }
    fn elem_name(&self, id: &usize) -> Ref<'_, QualName> {
        Ref::map(self.0.borrow(), |nodes| {
            // TreeSink::elem_name is only called on handles from create_element,
            // which always stores a name. Page bytes cannot supply a handle.
            nodes[*id].name.as_ref().expect("element handle")
        })
    }
    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> usize {
        self.push(Node {
            unsupported: name.local.as_ref() == "meta" && crate::input::rejects_meta(&attrs),
            name: Some(name),
            integration: flags.mathml_annotation_xml_integration_point,
            ..Node::default()
        })
    }
    fn is_mathml_annotation_xml_integration_point(&self, id: &usize) -> bool {
        self.0.borrow()[*id].integration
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
        let parent = self.0.borrow()[*sibling].parent;
        if let Some(p) = parent {
            self.insert(p, Some(*sibling), child);
        }
    }
    fn append_based_on_parent_node(&self, id: &usize, previous: &usize, child: NodeOrText<usize>) {
        if self.0.borrow()[*id].parent.is_some() {
            self.append_before_sibling(id, child);
        } else {
            self.append(previous, child);
        }
    }
    fn remove_from_parent(&self, id: &usize) {
        let mut nodes = self.0.borrow_mut();
        if let Some(p) = nodes[*id].parent.take() {
            nodes[p].children.retain(|i| i != id);
        }
    }
    fn reparent_children(&self, id: &usize, parent: &usize) {
        let mut nodes = self.0.borrow_mut();
        let children = std::mem::take(&mut nodes[*id].children);
        for &i in &children {
            nodes[i].parent = Some(*parent);
        }
        nodes[*parent].children.extend(children);
    }
    fn parse_error(&self, _: Cow<'static, str>) {}
    fn set_quirks_mode(&self, _: QuirksMode) {}
    fn add_attrs_if_missing(&self, _: &usize, _: Vec<Attribute>) {}
    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
}
