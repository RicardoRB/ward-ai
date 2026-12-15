//! `swift-xct-specific-matcher`: `XCTAssertEqual` or `XCTAssertNotEqual` against `true`, `false` or `nil`.
use super::trees::{child, children, compact, descendants, leaves, token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The comparisons a specific assertion replaces. `XCTAssertFalse` does not take an optional, so a
/// comparison with a boolean of a name this file declares as `Bool?` is left out.
#[must_use]
pub fn specific_matcher(root: &SyntaxNode) -> Vec<Span> {
    let optional_bools = optional_bool_names(root);
    descendants(root, "postfix_expression")
        .into_iter()
        .filter(|call| compared_with_literal(call, &optional_bools))
        .map(|call| call.span)
        .collect()
}

fn compared_with_literal(call: &SyntaxNode, optional_bools: &BTreeSet<String>) -> bool {
    let [callee, clause] = call.children.as_slice() else {
        return false;
    };
    if !matches!(compact(callee).as_str(), "XCTAssertEqual" | "XCTAssertNotEqual") {
        return false;
    }
    let Some(list) = child(clause, "function_call_argument_list") else {
        return false;
    };
    let arguments: Vec<&SyntaxNode> = children(list, "function_call_argument").collect();
    let [first, second, ..] = arguments.as_slice() else {
        return false;
    };
    [(first, second), (second, first)]
        .iter()
        .any(|(value, literal)| specific(value, literal, optional_bools))
}

fn specific(value: &SyntaxNode, literal: &SyntaxNode, optional_bools: &BTreeSet<String>) -> bool {
    let word = compact(literal);
    matches!(word.as_str(), "true" | "false" | "nil")
        && !has_optional_chain(value)
        && !(word != "nil" && last_name(value).is_some_and(|name| optional_bools.contains(&name)))
}

fn has_optional_chain(node: &SyntaxNode) -> bool {
    descendants(node, "postfix_operator")
        .into_iter()
        .any(|operator| compact(operator) == "?")
}

/// The last name of a plain name or member chain (`flag`, `options.flag`), none for any other expression.
fn last_name(argument: &SyntaxNode) -> Option<String> {
    let tokens: Vec<&str> = leaves(argument).into_iter().filter_map(token).collect();
    let chain = tokens
        .iter()
        .enumerate()
        .all(|(at, text)| (at % 2 == 1) == (*text == "."));
    let last = tokens.last().filter(|_| chain && tokens.len() % 2 == 1)?;
    Some((*last).to_owned())
}

/// The names the file declares with type `Bool?`, as a variable, a constant or a parameter.
fn optional_bool_names(root: &SyntaxNode) -> BTreeSet<String> {
    let optional = |annotation: &SyntaxNode| {
        matches!(compact(annotation).as_str(), ":Bool?" | ":Optional<Bool>")
    };
    let mut names = BTreeSet::new();
    for (kind, name) in [("pattern", "identifier_pattern"), ("parameter", "local_parameter_name")] {
        for owner in descendants(root, kind) {
            if let (Some(name), Some(annotation)) = (child(owner, name), child(owner, "type_annotation"))
                && optional(annotation)
            {
                names.insert(compact(name));
            }
        }
    }
    names
}
