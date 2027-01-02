//! Reads of a Java syntax tree that the null data-flow shares: annotations, kinds and literals.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The kinds of node that hold the annotations of a declaration.
pub(super) const HOLDERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];

/// The simple names of the annotations that say a declaration is never null.
pub(super) const NON_NULL: [&str; 3] = ["Nonnull", "NonNull", "NotNull"];

/// The first direct child of `kind`.
pub(crate) fn first<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// Every descendant of `node`, in source order, `node` excluded.
pub(crate) fn descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    crate::domain::checks::finder_checks::all_descendants(node)
}

/// The annotations written directly in `holder`, inside its modifiers if it has any.
pub(crate) fn annotations(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in &holder.children {
        if child.kind == "annotation" {
            out.push(child);
        } else if HOLDERS.contains(&child.kind.as_str()) {
            out.extend(annotations(child));
        }
    }
    out
}

/// The simple name of the annotation `node`.
pub(crate) fn simple_name(node: &SyntaxNode) -> String {
    let name = first(node, "qualifiedName").map_or_else(|| text(node), text);
    after_dot(&name).to_owned()
}

/// The part of `name` after its last dot.
pub(super) fn after_dot(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, simple)| simple)
}

/// Whether any of the annotations of `holder` says it is never null.
pub(super) fn non_null(holder: &SyntaxNode) -> bool {
    annotations(holder)
        .into_iter()
        .any(|note| NON_NULL.contains(&simple_name(note).as_str()))
}

/// The texts of the modifier children of `holder`.
pub(super) fn modifiers(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|child| HOLDERS.contains(&child.kind.as_str()))
        .map(text)
        .collect()
}

/// The text of the identifier child of `node`, empty when there is none.
pub(super) fn identifier(node: &SyntaxNode) -> String {
    first(node, "identifier").map(text).unwrap_or_default()
}

/// The operator of a binary expression: its middle child, or empty.
pub(super) fn operator(expression: &SyntaxNode) -> String {
    match expression.children.as_slice() {
        [left, middle, _] if left.kind == "expression" => text(middle),
        _ => String::new(),
    }
}

/// Whether `text` is a Java identifier: `[A-Za-z_$][A-Za-z0-9_$]*`.
pub(crate) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// Whether `text` is `null`, maybe cast and parenthesized:
/// `(?:\([A-Za-z0-9_.<>\[\]]*\))*\(*null\)*`.
pub(super) fn is_null_literal(text: &str) -> bool {
    let mut rest = text;
    loop {
        if parenthesized_null(rest) {
            return true;
        }
        match cast(rest) {
            Some(after) => rest = after,
            None => return false,
        }
    }
}

fn parenthesized_null(text: &str) -> bool {
    text.trim_start_matches('(')
        .strip_prefix("null")
        .is_some_and(|rest| rest.chars().all(|c| c == ')'))
}

fn cast(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('(')?;
    let end = inner.find(|c: char| !(c.is_ascii_alphanumeric() || "_.<>[]".contains(c)))?;
    inner[end..].strip_prefix(')')
}

/// Whether `text` is one string literal: `"(?:[^"\\]|\\.)*+"`.
pub(super) fn is_string(text: &str) -> bool {
    let Some(mut rest) = text.strip_prefix('"').map(str::chars) else {
        return false;
    };
    while let Some(c) = rest.next() {
        match c {
            '\\' if rest
                .next()
                .is_none_or(|escaped| escaped == '\n' || escaped == '\r') =>
            {
                return false;
            }
            '"' => return rest.next().is_none(),
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_name, is_null_literal, is_string};

    #[test]
    fn reads_the_literals() {
        assert!(is_null_literal("null"));
        assert!(is_null_literal("(null)"));
        assert!(is_null_literal("(String)null"));
        assert!(is_null_literal("(String)(null)"));
        assert!(!is_null_literal("nullable"));
        assert!(is_string("\"a\\\"b\""));
        assert!(!is_string("\"a\" + \"b\""));
        assert!(is_name("$a1"));
        assert!(!is_name("1a"));
    }
}
