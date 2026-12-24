//! The names that a `ref={name}` attribute hands an element to, in JSX that creates DOM elements.

use super::support::{child, code, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const EXPRESSION: &str = "singleExpression";

/// The start of each name under `root` that a `ref={name}` attribute hands its element to.
pub fn ref_names(root: &SyntaxNode) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    collect(root, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut BTreeSet<usize>) {
    if node.kind == "jsxAttribute" {
        found.extend(ref_name(node));
    }
    for child in &node.children {
        collect(child, found);
    }
}

/// The start of the name in `ref={name}`, also written `name!`, `name as T` or `(name)`.
fn ref_name(attribute: &SyntaxNode) -> Option<usize> {
    child(attribute, "JsxIdentifier").filter(|name| text(name) == "ref")?;
    let value = child(attribute, "jsxAttributeValue")?;
    let mut expression = child(child(value, "jsxExpressionContainer")?, EXPRESSION)?;
    loop {
        match code(expression).as_slice() {
            // TypeScript names it `identifierName`, JavaScript `identifier`.
            [name] if matches!(name.kind.as_str(), "identifierName" | "identifier") => return Some(name.span.start_offset()),
            [inner, mark, ..] if inner.kind == EXPRESSION && keeps_value(mark) => expression = inner,
            [open, sequence, _] if open.kind == "'('" => match code(sequence).as_slice() {
                [inner] => expression = inner,
                _ => return None,
            },
            _ => return None,
        }
    }
}

/// Whether the token after an expression leaves its value as it is: `!`, `as`, `satisfies`.
fn keeps_value(mark: &SyntaxNode) -> bool {
    matches!(mark.kind.as_str(), "'!'" | "'as'" | "satisfiesClause")
}
