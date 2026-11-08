//! Descriptions of nodes to be written: what a block means, not how it is
//! spelled. A [`Spec`] becomes text through a [`crate::Project`]or, in the
//! document's own format, when [`crate::Session::insert_node`] writes it.

use std::collections::BTreeMap;

use crate::tree::{Kind, NodeId, Tree};

/// A node and its subtree, described by meaning: kind, attributes (the
/// contract in [`Kind`]) and children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Spec>,
}

impl Spec {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            attrs: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    pub fn attr(mut self, key: &str, value: impl Into<String>) -> Self {
        self.attrs.insert(key.to_owned(), value.into());
        self
    }

    pub fn child(mut self, child: Spec) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Spec>) -> Self {
        self.children.extend(children);
        self
    }

    /// A text run (decoded; see the conventions on [`Kind`]).
    pub fn text(value: &str) -> Self {
        Self::new(Kind::Text).attr("value", value)
    }

    pub fn emphasis(inner: Vec<Spec>) -> Self {
        Self::new(Kind::Emphasis).children(inner)
    }

    pub fn strong(inner: Vec<Spec>) -> Self {
        Self::new(Kind::Strong).children(inner)
    }

    pub fn inline_code(value: &str) -> Self {
        Self::new(Kind::InlineCode).attr("value", value)
    }

    /// Inline math from its LaTeX source.
    pub fn math(source: &str) -> Self {
        Self::new(Kind::Math).attr("source", source)
    }

    /// A displayed equation from its LaTeX source.
    pub fn display_math(source: &str) -> Self {
        Self::math(source).attr("display", "true")
    }

    /// A paragraph of one text run.
    pub fn paragraph(text: &str) -> Self {
        Self::paragraph_of(vec![Self::text(text)])
    }

    pub fn paragraph_of(inlines: Vec<Spec>) -> Self {
        Self::new(Kind::Paragraph).children(inlines)
    }

    pub fn block_quote(blocks: Vec<Spec>) -> Self {
        Self::new(Kind::BlockQuote).children(blocks)
    }

    pub fn bullet_list(items: Vec<Vec<Spec>>) -> Self {
        Self::new(Kind::BulletList).children(
            items
                .into_iter()
                .map(|blocks| Self::new(Kind::ListItem).children(blocks)),
        )
    }

    pub fn ordered_list(start: u64, items: Vec<Vec<Spec>>) -> Self {
        Self::new(Kind::OrderedList)
            .attr("start", start.to_string())
            .children(
                items
                    .into_iter()
                    .map(|blocks| Self::new(Kind::ListItem).children(blocks)),
            )
    }

    /// A code block; `value` ends every line, the last included, in `\n`.
    pub fn code_block(language: Option<&str>, value: &str) -> Self {
        let block = Self::new(Kind::CodeBlock).attr("value", value);
        match language {
            Some(language) => block.attr("language", language),
            None => block,
        }
    }

    pub fn thematic_break() -> Self {
        Self::new(Kind::ThematicBreak)
    }

    /// A tree holding just this node under a document, with no source (every
    /// span empty): what a projector needs to write it.
    pub fn to_tree(&self) -> Tree {
        let mut tree = Tree::new(0);
        let root = tree.root();
        self.build(&mut tree, root);
        tree
    }

    fn build(&self, tree: &mut Tree, parent: NodeId) {
        #[allow(clippy::single_range_in_vec_init)]
        let id = tree.push(parent, self.kind.clone(), vec![0..0]);
        for (key, value) in &self.attrs {
            tree.set_attr(id, key, value);
        }
        for child in &self.children {
            child.build(tree, id);
        }
    }
}
