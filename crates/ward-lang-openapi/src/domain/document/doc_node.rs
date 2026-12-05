//! An immutable node of a parsed OpenAPI document, in the order of its file.
use crate::domain::yaml::syntax;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// What a node holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A mapping.
    Object,
    /// A sequence.
    Array,
    /// A text scalar.
    String,
    /// A number; the text is as written.
    Number,
    /// A boolean.
    Boolean,
    /// A null, also a key with nothing after it.
    Null,
}

/// One key and value of an object.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The key text.
    pub key: String,
    /// Where the key is written.
    pub key_span: Span,
    /// The value node.
    pub value: DocNode,
    /// Whether the key was written without quotes and YAML reads it as a number.
    pub numeric_key: bool,
}

/// The data of a node.
#[derive(Debug)]
pub struct NodeData {
    /// What the node holds.
    pub kind: Kind,
    /// The text of a scalar, or empty for an object and an array.
    pub text: String,
    /// The project-relative path of the file the node is written in.
    pub file: String,
    /// The JSON pointer of the node inside its file; the root is empty.
    pub pointer: String,
    /// Where the value is written.
    pub span: Span,
    /// Where the key of this node is written; none for a root and an array item.
    pub key_span: Option<Span>,
    /// The entries of an object in file order.
    pub entries: Vec<Entry>,
    /// The items of an array in file order.
    pub items: Vec<DocNode>,
}

/// A shared node. Two nodes are equal only when they are the same node: a node is a place in a
/// file, and two places with the same content are not the same place.
#[derive(Debug, Clone)]
pub struct DocNode(Arc<NodeData>);

impl PartialEq for DocNode {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for DocNode {}

impl Hash for DocNode {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

impl Deref for DocNode {
    type Target = NodeData;

    fn deref(&self) -> &NodeData {
        &self.0
    }
}

impl DocNode {
    /// A node from its data.
    #[must_use]
    pub fn new(data: NodeData) -> Self {
        Self(Arc::new(data))
    }

    /// The value of `key` in an object.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&DocNode> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| &entry.value)
    }

    /// The text of the scalar string at `key` of an object.
    #[must_use]
    pub fn string(&self, key: &str) -> Option<&str> {
        self.get(key)
            .filter(|child| child.kind == Kind::String)
            .map(|child| child.text.as_str())
    }

    /// The item at `index` of an array.
    #[must_use]
    pub fn at(&self, index: usize) -> Option<&DocNode> {
        self.items.get(index)
    }

    /// The value nodes of an object or the items of an array, in file order.
    #[must_use]
    pub fn children(&self) -> Vec<&DocNode> {
        if self.kind == Kind::Object {
            self.entries.iter().map(|entry| &entry.value).collect()
        } else {
            self.items.iter().collect()
        }
    }

    /// Where a finding about this node points: its key when it has one, else its value.
    #[must_use]
    pub fn anchor(&self) -> Span {
        self.key_span.unwrap_or(self.span)
    }

    /// Where Spectral reports this value: a YAML object or array that is the value of a key starts
    /// right after the colon of its key; every other value starts where it is written.
    ///
    /// shortcut: the colon is taken to follow the key directly and a file is JSON when its name
    /// ends in `.json`; upgrade when a key is written with a space before its colon.
    #[must_use]
    pub fn report_span(&self) -> Span {
        let Some(key) = self.key_span else {
            return self.span;
        };
        if self.is_scalar() || self.file.ends_with(".json") {
            return self.span;
        }
        Span::new(
            key.end_line(),
            key.end_column() + 1,
            self.span.end_line(),
            self.span.end_column(),
            key.end_offset() + 1,
            self.span.end_offset(),
        )
        .unwrap_or(self.span)
    }

    /// Whether the node is a scalar.
    #[must_use]
    pub fn is_scalar(&self) -> bool {
        self.kind != Kind::Object && self.kind != Kind::Array
    }

    /// The target text of a `$ref` object.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.string(super::REF)
    }
}

/// Builds the node tree of one file from the syntax tree the YAML parser read.
#[must_use]
pub fn build(file: &str, root: &SyntaxNode) -> DocNode {
    node(file, String::new(), root, None)
}

fn node(file: &str, pointer: String, syntax_node: &SyntaxNode, key_span: Option<Span>) -> DocNode {
    let kind = kind_of(&syntax_node.kind);
    let mut entries = Vec::new();
    let mut items = Vec::new();
    if kind == Kind::Object {
        for entry in &syntax_node.children {
            let (Some(key), Some(value)) = (entry.children.first(), entry.children.last()) else {
                continue;
            };
            let name = key.fields.get(syntax::VALUE).cloned().unwrap_or_default();
            let child = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
            entries.push(Entry {
                numeric_key: key.fields.contains_key(syntax::NUMERIC),
                value: node(file, child, value, Some(key.span)),
                key_span: key.span,
                key: name,
            });
        }
    } else if kind == Kind::Array {
        for item in &syntax_node.children {
            items.push(node(
                file,
                format!("{pointer}/{}", items.len()),
                item,
                None,
            ));
        }
    }
    DocNode::new(NodeData {
        kind,
        text: syntax_node
            .fields
            .get(syntax::VALUE)
            .cloned()
            .unwrap_or_default(),
        file: file.to_owned(),
        pointer,
        span: syntax_node.span,
        key_span,
        entries,
        items,
    })
}

fn kind_of(kind: &str) -> Kind {
    match kind {
        syntax::OBJECT => Kind::Object,
        syntax::ARRAY => Kind::Array,
        syntax::NUMBER => Kind::Number,
        syntax::BOOLEAN => Kind::Boolean,
        syntax::NULL => Kind::Null,
        _ => Kind::String,
    }
}

/// Parses a YAML or JSON text into nodes, for texts that are not specifications.
///
/// # Errors
/// Fails with the first problem when the text is not valid YAML or JSON.
pub fn parse_doc_node(file: &str, text: &str) -> Result<DocNode, String> {
    let result = crate::domain::yaml::parse(text);
    match result.diagnostics.first() {
        Some(problem) => Err(format!("{file} is not valid YAML or JSON: {}", problem.message)),
        None => Ok(build(file, &result.tree)),
    }
}
