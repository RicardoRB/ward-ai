//! The shapes of the syntax tree that reading delays needs, the same in the TypeScript and the
//! JavaScript trees.

use super::super::tree::{arguments_of, child_of, has_child, inner_of, singles};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

pub(super) const SINGLE: &str = "singleExpression";
pub(super) const ARGUMENTS: &str = "arguments";
const ARRAY: &str = "arrayLiteral";

pub(super) enum Body<'t> {
    Expression(&'t SyntaxNode),
    Block(&'t SyntaxNode),
}

/// The function that an expression is, when it is an arrow function or a function expression.
pub(super) fn function_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let function = child_of(unwrapped(expression), "anonymousFunction")?;
    Some(child_of(function, "arrowFunctionDeclaration").unwrap_or(function))
}

pub(super) fn body_of(function: &SyntaxNode) -> Option<Body<'_>> {
    let Some(arrow) = child_of(function, "arrowFunctionBody") else {
        return child_of(function, "functionBody").map(Body::Block);
    };
    child_of(arrow, SINGLE)
        .map(Body::Expression)
        .or_else(|| child_of(arrow, "functionBody").map(Body::Block))
}

/// The statements that stand directly in a function body.
pub(super) fn statements(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|child| child.kind == "sourceElements")
        .flat_map(|list| &list.children)
        .filter_map(|element| child_of(element, "statement"))
        .filter_map(|statement| statement.children.first())
        .collect()
}

/// The expressions a statement evaluates directly, each with whether the statement returns it.
pub(super) fn statement_values(statement: &SyntaxNode) -> Vec<(bool, &SyntaxNode)> {
    match statement.kind.as_str() {
        "expressionStatement" => singles(statement).into_iter().map(|value| (false, value)).collect(),
        "returnStatement" => singles(statement).into_iter().map(|value| (true, value)).collect(),
        "variableStatement" => child_of(statement, "variableDeclarationList")
            .into_iter()
            .flat_map(|list| &list.children)
            .filter_map(|declaration| child_of(declaration, SINGLE))
            .map(|value| (false, value))
            .collect(),
        _ => Vec::new(),
    }
}

/// The expression without its parentheses, type assertion or non-null mark.
pub(super) fn unwrapped(expression: &SyntaxNode) -> &SyntaxNode {
    let expression = inner_of(expression);
    let asserted = child_of(expression, "asExpression").is_some() || has_child(expression, "'!'") && expression.children.len() == 2;
    match child_of(expression, SINGLE) {
        Some(inner) if asserted => unwrapped(inner),
        _ => expression,
    }
}

/// The identifier that an expression is, when it is one name.
pub(super) fn single_name(expression: &SyntaxNode) -> Option<&str> {
    let expression = unwrapped(expression);
    let [only] = expression.children.as_slice() else {
        return None;
    };
    matches!(only.kind.as_str(), "identifier" | "identifierName" | "identifierReference")
        .then(|| first_word(only))
        .flatten()
}

/// The object and the member of `object.member` or `object?.member`.
pub(super) fn member_of(expression: &SyntaxNode) -> Option<(&SyntaxNode, &str)> {
    let expression = unwrapped(expression);
    let [object, dot, member] = expression.children.as_slice() else {
        return None;
    };
    let dotted = matches!(dot.kind.as_str(), "'.'" | "'?.'");
    let name = first_word(member)?;
    dotted.then_some((object, name))
}

pub(super) fn first_word(node: &SyntaxNode) -> Option<&str> {
    leaves(node).first().map(|leaf| leaf_text(leaf))
}

/// The name of a pattern that binds one name.
pub(super) fn single_word(pattern: &SyntaxNode) -> Option<&str> {
    match leaves(pattern).as_slice() {
        [leaf] => Some(leaf_text(leaf)),
        _ => None,
    }
}

pub(super) fn is_promisify(value: &SyntaxNode) -> bool {
    let Some(callee) = value.children.first().filter(|_| child_of(value, ARGUMENTS).is_some()) else {
        return false;
    };
    single_name(callee).or_else(|| member_of(callee).map(|(_, member)| member)) == Some("promisify")
}

/// The module of `require('module')`.
pub(super) fn required_module(value: &SyntaxNode) -> Option<String> {
    if value.children.first().and_then(single_name) != Some("require") {
        return None;
    }
    let arguments = child_of(value, ARGUMENTS).map(arguments_of)?;
    let [argument] = arguments.as_slice() else {
        return None;
    };
    let word = first_word(argument)?;
    let quoted = word.len() > 1 && word.starts_with(['\'', '"']);
    quoted.then(|| word[1..word.len() - 1].to_owned())
}

/// The `{ .. }` of a destructuring pattern, which the two trees wrap differently.
pub(super) fn object_pattern(pattern: &SyntaxNode) -> Option<&SyntaxNode> {
    child_of(pattern, "objectLiteral").or_else(|| (pattern.kind == "objectLiteral").then_some(pattern))
}

/// The elements of the array that is the first argument of `call`.
pub(super) fn array_elements(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    let array = first_argument(call).and_then(|first| child_of(first, ARRAY));
    array
        .and_then(|array| child_of(array, "elementList"))
        .map(|list| list.children.iter().filter_map(|element| child_of(element, SINGLE)).collect())
        .unwrap_or_default()
}

/// The expression of the first argument of `call`.
pub(super) fn first_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let arguments = child_of(call, ARGUMENTS).map(arguments_of).unwrap_or_default();
    arguments.first().and_then(|argument| child_of(argument, SINGLE))
}
