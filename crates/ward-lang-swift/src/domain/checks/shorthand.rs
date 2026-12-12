//! Checks of the shorthand argument names `$0`, `$1` of a closure.
use super::trees::{descendants, end_line, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The most lines a closure may span and still use shorthand argument names.
const MAX_LINES: usize = 5;

/// `swift-shorthand-argument`: the first `$0`-style name of a closure that spans more than five
/// lines; a name of a nested closure belongs to that closure.
#[must_use]
pub fn shorthand_argument(root: &SyntaxNode) -> Vec<Span> {
    let closures = std::iter::once(root).filter(|node| node.kind == "closure_expression").chain(descendants(root, "closure_expression"));
    closures
        .filter(|closure| end_line(closure) - closure.span.start_line() + 1 > MAX_LINES)
        .filter_map(first_shorthand)
        .collect()
}

fn first_shorthand(closure: &SyntaxNode) -> Option<Span> {
    closure.children.iter().find_map(find_in)
}

fn find_in(node: &SyntaxNode) -> Option<Span> {
    if node.kind == "closure_expression" {
        return None;
    }
    if token(node).is_some_and(is_shorthand) {
        return Some(node.span);
    }
    node.children.iter().find_map(find_in)
}

fn is_shorthand(text: &str) -> bool {
    text.strip_prefix('$').is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}
