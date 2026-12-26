//! The check of the parameters that a function only hands to itself.
//!
//! shortcut: reads function declarations by name and simple parameters; a method, an arrow
//! function and a destructured parameter are left alone, and so is a function whose name the
//! body mentions other than as a callee, which may bind another function of that name.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const PARAMETERS: [&str; 4] = ["requiredParameter", "optionalParameter", "formalParameterArg", "lastFormalParameterArg"];
const PATTERNS: [&str; 4] = ["bindingPattern", "objectLiteral", "arrayLiteral", "'...'"];

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

/// The identifier tokens of the node with the text of `name`, by offset.
fn occurrences(node: &SyntaxNode, name: &str) -> BTreeSet<usize> {
    leaves(node)
        .into_iter()
        .filter(|token| token.kind == "Identifier" && leaf_text(token) == name)
        .map(|token| token.span.start_offset())
        .collect()
}

/// The identifier of each parameter that is a plain name, with its position, or `None` for a
/// pattern.
fn parameters(function: &SyntaxNode) -> Vec<Option<&SyntaxNode>> {
    visits(function, &|kind| PARAMETERS.contains(&kind))
        .into_iter()
        .filter(|visit| {
            !visit
                .ancestors
                .iter()
                .any(|part| part.kind == "functionBody" || PARAMETERS.contains(&part.kind.as_str()))
        })
        .map(|visit| {
            let plain = visits(visit.node, &|kind| PATTERNS.contains(&kind)).is_empty();
            plain.then(|| leaves(visit.node).into_iter().find(|token| token.kind == "Identifier")).flatten()
        })
        .collect()
}

/// The offsets of the parameter `position` written as the plain argument at that position of a
/// call to `function` inside `body`.
fn handed_back(body: &SyntaxNode, function: &str, position: usize, name: &str) -> BTreeSet<usize> {
    visits(body, &|kind| kind == "singleExpression")
        .into_iter()
        .filter_map(|visit| {
            let [callee, arguments] = visit.node.children.as_slice() else {
                return None;
            };
            (arguments.kind == "arguments" && text(callee) == function).then_some(arguments)
        })
        .filter_map(|arguments| {
            let list = child(arguments, "argumentList").unwrap_or(arguments);
            let argument = list.children.iter().filter(|part| part.kind == "argument").nth(position)?;
            let tokens = leaves(argument);
            let [token] = tokens.as_slice() else {
                return None;
            };
            (token.kind == "Identifier" && leaf_text(token) == name).then(|| token.span.start_offset())
        })
        .collect()
}

/// The offsets of the callee name of each call to `function` inside `body`.
fn call_names(body: &SyntaxNode, function: &str) -> BTreeSet<usize> {
    visits(body, &|kind| kind == "singleExpression")
        .into_iter()
        .filter_map(|visit| {
            let [callee, arguments] = visit.node.children.as_slice() else {
                return None;
            };
            (arguments.kind == "arguments" && text(callee) == function).then(|| callee.span.start_offset())
        })
        .collect()
}

/// A parameter of a function whose every use is the same argument of a call of the function to
/// itself: it changes nothing the function returns or does.
#[must_use]
pub fn parameters_only_used_in_recursion(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "functionDeclaration")
        .into_iter()
        .flat_map(|visit| {
            let function = visit.node;
            let (Some(name), Some(body)) = (child(function, "identifier").map(text), child(function, "functionBody")) else {
                return Vec::new();
            };
            // a name that the body also binds or reads other than as a callee may be another function
            if occurrences(body, &name) != call_names(body, &name) {
                return Vec::new();
            }
            parameters(function)
                .into_iter()
                .enumerate()
                .filter_map(|(position, parameter)| {
                    let parameter = parameter?;
                    let own = text(parameter);
                    let used = occurrences(body, &own);
                    let recursive = handed_back(body, &name, position, &own);
                    (!used.is_empty() && used == recursive).then_some(parameter.span)
                })
                .collect()
        })
        .collect()
}
