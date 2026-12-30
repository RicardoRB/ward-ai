//! `swift-accessibility-trait-for-button`: a tap gesture on a view that does not say it is a button.
use super::trees::{child, compact, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Modifiers that give a view its traits, or take it out of the accessibility tree.
const TRAIT_MODIFIERS: &[&str] = &[
    "accessibilityAddTraits",
    "accessibilityRemoveTraits",
    "accessibilityElement",
    "accessibilityHidden",
];
/// The labels of the older `accessibility(_:)` modifier that do the same.
const TRAIT_LABELS: &[&str] = &["addTraits", "removeTraits", "hidden"];

/// The tap gestures with no trait modifier before them in their chain, nor on the view or a view
/// that holds it after them.
#[must_use]
pub fn tap_without_trait(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    walk(root, &mut Vec::new(), &mut found);
    found
}

fn walk<'a>(node: &'a SyntaxNode, ancestors: &mut Vec<&'a SyntaxNode>, found: &mut Vec<Span>) {
    if node.kind == "postfix_expression"
        && let Some(tap) = node.children.first().filter(|callee| member(callee) == Some("onTapGesture"))
        && !chain_has_trait(tap)
        && !ancestors.iter().any(|ancestor| ancestor.kind == "postfix_expression" && mentions_trait(ancestor))
    {
        found.push(node.span);
    }
    ancestors.push(node);
    node.children.iter().for_each(|part| walk(part, ancestors, found));
    ancestors.pop();
}

/// The member name of a `base.name` expression.
fn member(node: &SyntaxNode) -> Option<&str> {
    let [base, dot, name] = node.children.iter().as_slice() else { return None };
    (base.kind == "postfix_expression" && token(dot) == Some("."))
        .then(|| leaves(name).first().copied().and_then(token))?
}

/// Whether a modifier applied before the tap, on the same chain, gives a trait.
fn chain_has_trait(tap: &SyntaxNode) -> bool {
    let mut node = tap;
    while let Some(base) = node.children.first() {
        if base.kind == "postfix_expression" && is_trait_call(base) {
            return true;
        }
        node = base;
    }
    false
}

fn is_trait_call(node: &SyntaxNode) -> bool {
    match node.children.first().and_then(member) {
        Some("accessibility") => first_label(node).is_some_and(|label| TRAIT_LABELS.contains(&label.as_str())),
        Some(name) => TRAIT_MODIFIERS.contains(&name),
        None => false,
    }
}

fn first_label(call: &SyntaxNode) -> Option<String> {
    let clause = child(call, "function_call_argument_clause")?;
    let argument = descendants(clause, "function_call_argument").into_iter().next()?;
    child(argument, "label_identifier").map(compact)
}

fn mentions_trait(node: &SyntaxNode) -> bool {
    leaves(node).into_iter().filter_map(token).any(|name| TRAIT_MODIFIERS.contains(&name))
        || is_trait_call(node)
        || descendants(node, "postfix_expression").into_iter().any(is_trait_call)
}
