//! `swift-accessibility-trait-for-button`: a tap gesture on a view that does not say it is a button.
use super::trees::{child, compact, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Modifiers that take a view, or a view it holds, out of the accessibility tree or group it.
const TREE_MODIFIERS: &[&str] = &["accessibilityElement", "accessibilityHidden"];
/// The traits that say a view can be tapped.
const TAPPABLE: &[&str] = &["isButton", "isLink"];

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

/// Whether the call says the view is a button or a link, or takes it out of the accessibility tree.
fn is_trait_call(node: &SyntaxNode) -> bool {
    let argument = first_argument(node);
    let label = argument.and_then(|argument| child(argument, "label_identifier")).map(compact);
    let gives = || argument.and_then(|argument| argument.children.last()).is_some_and(|value| gives_tappable(&compact(value)));
    match node.children.first().and_then(member) {
        Some("accessibilityAddTraits") => gives(),
        Some("accessibility") => match label.as_deref() {
            Some("addTraits") => gives(),
            label => label == Some("hidden") && !says_false(argument),
        },
        // `.accessibilityHidden(false)` leaves the view where it is
        Some("accessibilityHidden") => !says_false(argument),
        Some(name) => TREE_MODIFIERS.contains(&name),
        None => false,
    }
}

/// Whether a written set of traits holds a button or a link trait, on both sides of a ternary.
fn gives_tappable(traits: &str) -> bool {
    if let Some((_, branches)) = traits.split_once('?') {
        return branches.split_once(':').is_some_and(|(then, otherwise)| gives_tappable(then) && gives_tappable(otherwise));
    }
    traits
        .trim_matches(['[', ']'])
        .split(',')
        .any(|one| one.rsplit_once('.').is_some_and(|(_, name)| TAPPABLE.contains(&name)))
}

fn says_false(argument: Option<&SyntaxNode>) -> bool {
    argument.and_then(|argument| argument.children.last()).is_some_and(|value| compact(value) == "false")
}

fn first_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let clause = child(call, "function_call_argument_clause")?;
    descendants(clause, "function_call_argument").into_iter().next()
}

fn mentions_trait(node: &SyntaxNode) -> bool {
    is_trait_call(node) || descendants(node, "postfix_expression").into_iter().any(is_trait_call)
}
