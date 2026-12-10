//! The syntax tree that rules see.

use super::span::Span;
use std::collections::BTreeMap;

/// One node of the syntax tree: a kind, the region it covers, named fields and children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    /// The grammar rule or token kind.
    pub kind: String,
    /// The region the node covers.
    pub span: Span,
    /// Extra facts of the node by name.
    pub fields: BTreeMap<String, String>,
    /// The nodes below this one, in source order.
    pub children: Vec<SyntaxNode>,
}

impl SyntaxNode {
    /// A node without fields or children.
    #[must_use]
    pub fn leaf(kind: impl Into<String>, span: Span) -> Self {
        Self {
            kind: kind.into(),
            span,
            fields: BTreeMap::new(),
            children: Vec::new(),
        }
    }
}
