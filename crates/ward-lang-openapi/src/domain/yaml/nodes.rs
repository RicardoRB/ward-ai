//! Builds the nodes of the tree described by [`syntax`].

use super::scalars::kind_of;
use super::syntax;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

pub(super) fn scalar(kind: &str, span: Span, value: String) -> SyntaxNode {
    let fields = [(syntax::VALUE.to_owned(), value)].into();
    SyntaxNode {
        kind: kind.to_owned().into(),
        span,
        fields,
        children: Vec::new().into(),
    }
}

/// The null value of a key with nothing after it, as a zero-width node at `at`.
pub(super) fn null_at(at: Span) -> SyntaxNode {
    scalar(syntax::NULL, at, String::new())
}

pub(super) fn key(span: Span, value: String) -> SyntaxNode {
    scalar(syntax::KEY, span, value)
}

/// A key written without quotes that YAML reads as a number, such as `200:`.
pub(super) fn plain_key(span: Span, value: String) -> SyntaxNode {
    let numeric = kind_of(&value) == syntax::NUMBER;
    let mut node = key(span, value);
    if numeric {
        node.fields.insert(syntax::NUMERIC.to_owned(), "true".to_owned());
    }
    node
}

pub(super) fn entry(key: SyntaxNode, value: SyntaxNode) -> SyntaxNode {
    SyntaxNode {
        kind: syntax::ENTRY.into(),
        span: cover(&key.span, &value.span),
        fields: ward_analysis_api::domain::ir::Fields::default(),
        children: vec![key, value].into(),
    }
}

/// An object of `entries` that is written over `whole`.
pub(super) fn object(entries: Vec<SyntaxNode>, whole: Span) -> SyntaxNode {
    collection(syntax::OBJECT, entries, whole)
}

/// An array of `items` that is written over `whole`.
pub(super) fn array(items: Vec<SyntaxNode>, whole: Span) -> SyntaxNode {
    collection(syntax::ARRAY, items, whole)
}

fn collection(kind: &'static str, children: Vec<SyntaxNode>, whole: Span) -> SyntaxNode {
    SyntaxNode {
        kind: kind.into(),
        span: whole,
        fields: ward_analysis_api::domain::ir::Fields::default(),
        children: children.into(),
    }
}

/// The node as an expanded alias: it keeps the children and the alias site's position.
pub(super) fn alias(original: &SyntaxNode, site: Span, name: &str) -> SyntaxNode {
    let at = original.span;
    let mut fields = original.fields.clone();
    fields.insert(syntax::ALIAS.to_owned(), name.to_owned());
    fields.insert(
        syntax::ORIGIN.to_owned(),
        format!("{}:{}", at.start_line(), at.start_column()),
    );
    SyntaxNode {
        kind: original.kind.clone(),
        span: site,
        fields,
        children: original.children.clone(),
    }
}

/// The region from the start of `first` to the end of `last`; `first` when `last` ends before it,
/// which a `<<` merge of an earlier mapping can cause.
pub(super) fn cover(first: &Span, last: &Span) -> Span {
    Span::new(
        first.start_line(),
        first.start_column(),
        last.end_line(),
        last.end_column(),
        first.start_offset(),
        last.end_offset(),
    )
    .unwrap_or(*first)
}
