//! The promise values that flow into a void return: a function declared to return void, a
//! variable declared as returning void, and a call argument whose parameter returns void.

use super::{ARGUMENTS, EXPRESSION, SEQUENCE, children, is_promise, type_of};
use crate::domain::checks::lint::text::{has_token, last, nodes_of, text_of};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::regex::JavaRegex;

const FUNCTION_DECLARATION: &str = "functionDeclaration";
const ARROW_FUNCTION: &str = "arrowFunctionDeclaration";
const FUNCTIONS: [&str; 3] = [FUNCTION_DECLARATION, ARROW_FUNCTION, "anonymousFunction"];

static VOID_ANNOTATION: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new(":\\s*void").expect("the void annotation pattern"));
static PROMISE_RESULT: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("=>\\s*Promise\\b").expect("the promise result pattern"));
static VOID_RESULT: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("=>\\s*void$").expect("the void result pattern"));

/// Every promise that flows into a void return of the unit.
pub(super) fn void_promises<'a>(
    root: &'a SyntaxNode,
    types: &UnitTypeFacts,
) -> Vec<&'a SyntaxNode> {
    let mut found = functions(root, types);
    found.extend(variables(root, types));
    found.extend(arguments(root, types));
    found
}

/// A promise returned from a function whose declared return type is void.
fn functions<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<&'a SyntaxNode> {
    nodes_of(root, FUNCTION_DECLARATION)
        .into_iter()
        .chain(nodes_of(root, ARROW_FUNCTION))
        .flat_map(returned_values)
        .filter(|value| {
            type_of(types, value).is_some_and(|ty| is_promise(ty) || is_promise_function(ty))
        })
        .collect()
}

/// A promise-returning value stored in a variable whose declared type returns void.
fn variables<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<&'a SyntaxNode> {
    nodes_of(root, "variableDeclaration")
        .into_iter()
        .filter(|declaration| type_of(types, declaration).is_some_and(returns_void))
        .filter_map(last)
        .filter(|value| {
            value.kind == EXPRESSION && type_of(types, value).is_some_and(is_promise_function)
        })
        .collect()
}

/// A promise-returning function argument whose parameter is typed as returning void.
fn arguments<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    for call in nodes_of(root, EXPRESSION) {
        if let [_, arguments] = call.children.as_slice()
            && arguments.kind == ARGUMENTS
            && let Some(target) = types.call_target(&call.span)
        {
            found.extend(void_arguments(arguments, target, types));
        }
    }
    found
}

fn void_arguments<'a>(
    arguments: &'a SyntaxNode,
    target: &CallTarget,
    types: &UnitTypeFacts,
) -> Vec<&'a SyntaxNode> {
    plain_arguments(arguments)
        .into_iter()
        .zip(&target.parameters)
        .filter(|(value, parameter)| {
            type_of(types, value).is_some_and(is_promise_function) && returns_void(parameter)
        })
        .map(|(value, _)| value)
        .collect()
}

/// The expressions of the direct arguments of a call, without the spread arguments.
fn plain_arguments(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    children(arguments, "argumentList")
        .flat_map(|list| children(list, "argument"))
        .filter(|argument| !has_token(argument, "..."))
        .flat_map(|argument| children(argument, EXPRESSION))
        .collect()
}

fn is_promise_function(ty: &TypeRef) -> bool {
    PROMISE_RESULT.is_match(&ty.name)
}

fn returns_void(ty: &TypeRef) -> bool {
    VOID_RESULT.is_match(&ty.name)
}

/// The values returned by a function whose own return annotation is void, else none.
fn returned_values(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    if !declares_void(function) {
        return Vec::new();
    }
    return_statements(function)
        .into_iter()
        .flat_map(|statement| children(statement, SEQUENCE))
        .collect()
}

fn declares_void(function: &SyntaxNode) -> bool {
    is_void(function) || children(function, "callSignature").any(is_void)
}

/// Whether a node has a direct type annotation of void.
fn is_void(node: &SyntaxNode) -> bool {
    children(node, "typeAnnotation")
        .any(|annotation| VOID_ANNOTATION.is_whole_match(&text_of(annotation)))
}

/// The return statements of a function body, not those of nested functions.
fn return_statements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in &node.children {
        if child.kind == "returnStatement" {
            out.push(child);
        } else if !FUNCTIONS.contains(&child.kind.as_str()) {
            out.extend(return_statements(child));
        }
    }
    out
}
