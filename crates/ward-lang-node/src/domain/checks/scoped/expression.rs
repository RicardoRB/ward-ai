//! Reading an expression through what only groups or types it, for the scoped checks.

use super::support::{child, code, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const SINGLE: &str = "singleExpression";

/// The expression inside parentheses, `as`, `satisfies`, `<T>` and `!`.
pub fn bare(node: &SyntaxNode) -> &SyntaxNode {
    let parts = code(node);
    let inner = match parts.as_slice() {
        [only] if only.kind == "expressionSequence" => Some(*only),
        [open, sequence, _] if open.kind == "'('" => Some(*sequence),
        [arguments, sequence] if arguments.kind == "typeArguments" => Some(*sequence),
        [value, keyword, _] if keyword.kind == "'as'" => Some(*value),
        [value, clause] if clause.kind == "satisfiesClause" => Some(*value),
        [value, mark] if mark.kind == "'!'" => Some(*value),
        _ => None,
    };
    match inner {
        Some(inner) if inner.kind == "expressionSequence" => match code(inner).as_slice() {
            [only] => bare(only),
            _ => inner,
        },
        Some(inner) => bare(inner),
        None => node,
    }
}

/// The object and the member name of `object.name`.
pub fn member(node: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    match code(bare(node)).as_slice() {
        [object, dot, name] if object.kind == SINGLE && (dot.kind == "'.'" || dot.kind == "'?.'") && name.kind != SINGLE => Some((*object, text(name))),
        _ => None,
    }
}

/// The name of an expression that is one identifier.
pub fn name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let found = bare(node);
    let only = child(found, "identifierName").or_else(|| child(found, "identifier"))?;
    (code(found).len() == 1).then_some(only)
}

/// The node of `kind` under `root` that covers exactly `span`.
pub fn node_at<'t>(root: &'t SyntaxNode, span: &Span, kind: &str) -> Option<&'t SyntaxNode> {
    if root.kind == kind && root.span.start_offset() == span.start_offset() && root.span.end_offset() == span.end_offset() {
        return Some(root);
    }
    root.children
        .iter()
        .filter(|child| child.span.start_offset() <= span.start_offset() && span.end_offset() <= child.span.end_offset())
        .find_map(|child| node_at(child, span, kind))
}
