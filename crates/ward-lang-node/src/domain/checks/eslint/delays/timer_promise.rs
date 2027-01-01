//! `new Promise(..)` that only a timer resolves, which is a pause.

use super::super::tree::child_of;
use super::bound::{Bound, TIMER};
use super::syntax::{Body, body_of, first_argument, first_word, function_of, member_of, single_name, statement_values, statements};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

const GLOBAL_OBJECTS: [&str; 2] = ["globalThis", "window"];

/// `new Promise(executor)` whose executor settles the promise from a timer.
pub(super) fn is_timer_promise(bound: &Bound<'_>, expression: &SyntaxNode) -> bool {
    let constructs_promise = expression.children.get(1).and_then(single_name_or_leaf) == Some("Promise");
    let executor = first_argument(expression).and_then(function_of);
    constructs_promise && executor.is_some_and(|executor| settles_by_timer(bound, executor))
}

fn settles_by_timer(bound: &Bound<'_>, executor: &SyntaxNode) -> bool {
    let parameters = parameters_of(executor);
    let Some(body) = body_of(executor) else {
        return false;
    };
    let top: Vec<&SyntaxNode> = match body {
        Body::Expression(expression) => vec![expression],
        Body::Block(block) => statements(block).into_iter().flat_map(statement_values).map(|(_, value)| value).collect(),
    };
    top.into_iter().any(|call| is_settling_timer(bound, call, &parameters) && only_in_timer(executor, call, &parameters))
}

/// `setTimeout(resolve, ms)` or `setTimeout(() => resolve(value), ms)`.
fn is_settling_timer(bound: &Bound<'_>, call: &SyntaxNode, parameters: &[String]) -> bool {
    let Some(callee) = call.children.first() else {
        return false;
    };
    let global = match single_name(callee) {
        Some(name) => name == TIMER && bound.is_callback_timer(),
        None => member_of(callee).is_some_and(|(object, member)| {
            member == TIMER && single_name(object).is_some_and(|object| GLOBAL_OBJECTS.contains(&object))
        }),
    };
    let callback = first_argument(call);
    global && callback.is_some_and(|callback| settles(callback, parameters))
}

/// Whether the timer callback is a resolving parameter, or calls one.
fn settles(callback: &SyntaxNode, parameters: &[String]) -> bool {
    let is_parameter = |name: &str| parameters.iter().any(|parameter| parameter == name);
    if single_name(callback).is_some_and(is_parameter) {
        return true;
    }
    let calls_parameter = |value: &SyntaxNode| value.children.first().and_then(single_name).is_some_and(is_parameter);
    match function_of(callback).and_then(body_of) {
        Some(Body::Expression(expression)) => calls_parameter(expression),
        Some(Body::Block(block)) => statements(block)
            .into_iter()
            .flat_map(statement_values)
            .any(|(_, value)| calls_parameter(value)),
        None => false,
    }
}

/// Whether nothing but the timer resolves the promise: a timer beside another way to resolve it is
/// a time limit, not a pause.
fn only_in_timer(executor: &SyntaxNode, timer: &SyntaxNode, parameters: &[String]) -> bool {
    let Some(resolve) = parameters.first() else {
        return true;
    };
    let body = child_of(executor, "arrowFunctionBody").or_else(|| child_of(executor, "functionBody"));
    body.is_some_and(|body| count_words(body, resolve) == count_words(timer, resolve))
}

fn count_words(node: &SyntaxNode, word: &str) -> usize {
    leaves(node).into_iter().filter(|leaf| leaf_text(leaf) == word).count()
}

/// The names of the parameters, in order.
fn parameters_of(function: &SyntaxNode) -> Vec<String> {
    let Some(parameters) = child_of(function, "arrowFunctionParameters") else {
        return child_of(function, "formalParameterList").map(listed_names).unwrap_or_default();
    };
    match child_of(parameters, "formalParameterList") {
        Some(list) => listed_names(list),
        None => first_word(parameters).map(str::to_owned).into_iter().collect(),
    }
}

fn listed_names(list: &SyntaxNode) -> Vec<String> {
    list.children
        .iter()
        .filter(|parameter| !parameter.children.is_empty())
        .filter_map(first_word)
        .map(str::to_owned)
        .collect()
}

/// The name of `new`'s constructor, which the tree writes as an expression or as a bare identifier.
fn single_name_or_leaf(node: &SyntaxNode) -> Option<&str> {
    match node.kind.as_str() {
        "identifier" => first_word(node),
        _ => single_name(node),
    }
}
