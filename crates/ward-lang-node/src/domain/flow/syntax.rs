//! Reads the TypeScript and JavaScript trees for the lowering, as `NodeFlowSyntax`, `NodeSyntax` and
//! `NodeExpressions` do: bodies, statements, wrapped expressions and the operators that split.

use crate::domain::syntax::{all_of, first_of, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use super::{BINARY_PARTS, CONDITIONAL_PARTS, PARENTHESIZED_PARTS};

const SINGLE: &str = "singleExpression";
const EXPRESSION_SEQUENCE: &str = "expressionSequence";
const IDENTIFIER_TOKEN: &str = "Identifier";

/// Nodes whose contents are types, which name no variable.
pub(super) const SKIPPED: [&str; 3] = ["typeAnnotation", "typeArguments", "typeParameters"];

const FUNCTIONS: [&str; 9] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "propertyAssignment",
];

const LOGICAL: [&str; 3] = ["&&", "||", "??"];
const ASSIGNMENTS: [&str; 13] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=", "**=",
];
const CALL_TOKENS: [&str; 3] = ["new", "await", "throw"];

/// The tokens of `node` joined by single spaces, so that its words stay apart.
pub(super) fn spaced(node: &SyntaxNode) -> String {
    crate::domain::syntax::leaves(node)
        .into_iter()
        .map(crate::domain::syntax::leaf_text)
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first identifier token under `node`.
pub(super) fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == IDENTIFIER_TOKEN {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

/// `node` without the expression sequences and parentheses around it.
pub(super) fn unwrap(expression: &SyntaxNode) -> &SyntaxNode {
    let mut current = expression;
    loop {
        let inner = parts(current);
        if current.kind == EXPRESSION_SEQUENCE && inner.len() == 1 {
            current = inner[0];
        } else if is_parenthesized(current) {
            current = inner[1];
        } else {
            return current;
        }
    }
}

/// Whether `node` is a function with a body, which is lowered as its own graph.
pub(super) fn is_function(node: &SyntaxNode) -> bool {
    FUNCTIONS.contains(&node.kind.as_str()) && body(node).is_some()
}

/// The `functionBody` or `arrowFunctionBody` of a function, none for an overload signature.
pub(super) fn body(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(function);
    first_of(&inner, "functionBody").or_else(|| first_of(&inner, "arrowFunctionBody"))
}

/// The statements of a body or a block, in source order.
pub(super) fn statements(container: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(container) {
        if part.kind == "sourceElements" {
            for element in all_of(&parts(part), "sourceElement") {
                found.extend(first_of(&parts(element), "statement"));
            }
        } else if part.kind == "statementList" {
            found.extend(all_of(&parts(part), "statement"));
        }
    }
    found
}

/// Whether `node` is `( expression )`.
pub(super) fn is_parenthesized(node: &SyntaxNode) -> bool {
    let inner = parts(node);
    node.kind == SINGLE && inner.len() == PARENTHESIZED_PARTS && text(inner[0]) == "("
}

/// The right side of an assignment, or the expression itself when it is none.
pub(super) fn assigned_value(expression: &SyntaxNode) -> &SyntaxNode {
    let inner = parts(expression);
    if expression.kind == SINGLE
        && inner.len() == BINARY_PARTS
        && ASSIGNMENTS.contains(&text(inner[1]).as_str())
    {
        return unwrap(inner[2]);
    }
    expression
}

/// Whether the expression is `a && b`, `a || b` or `a ?? b`.
pub(super) fn is_logical(expression: &SyntaxNode) -> bool {
    let inner = parts(expression);
    expression.kind == SINGLE && inner.len() == BINARY_PARTS && LOGICAL.contains(&text(inner[1]).as_str())
}

/// Whether the expression is `c ? a : b`.
pub(super) fn is_ternary(expression: &SyntaxNode) -> bool {
    let inner = parts(expression);
    expression.kind == SINGLE && inner.len() == CONDITIONAL_PARTS && text(inner[1]) == "?"
}

/// Whether a subtree can throw: it calls, allocates, awaits or throws.
pub(super) fn may_throw(node: &SyntaxNode) -> bool {
    if is_function(node) {
        return false;
    }
    if node.kind == "arguments"
        || node.children.is_empty() && CALL_TOKENS.contains(&text(node).as_str())
    {
        return true;
    }
    node.children.iter().any(may_throw)
}

/// Whether `node` holds an `await` outside any nested function.
pub(super) fn suspends(node: &SyntaxNode) -> bool {
    if is_function(node) {
        return false;
    }
    if node.children.is_empty() {
        return text(node) == "await";
    }
    node.children.iter().any(suspends)
}

/// Whether a node names a variable in an expression, in either grammar's shape.
pub(super) fn is_name(kind: &str) -> bool {
    matches!(
        kind,
        "identifierName" | "identifierOrKeyWord" | "identifier"
    )
}

/// The identifier token under a node that holds the name.
pub(super) fn leaf_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == IDENTIFIER_TOKEN {
        return Some(node);
    }
    if is_name(&node.kind) && node.children.len() == 1 && node.children[0].children.is_empty() {
        return Some(&node.children[0]);
    }
    node.children.iter().find_map(leaf_of)
}

/// The identifier of a plain variable reference.
pub(super) fn simple_target(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(node);
    if node.kind == SINGLE && inner.len() == 1 && is_name(&inner[0].kind) {
        return leaf_of(inner[0]);
    }
    None
}

/// Whether a node is a declaration keyword, such as `let`.
pub(super) fn is_keyword(node: &SyntaxNode) -> bool {
    node.kind == "identifierName" && matches!(text(node).as_str(), "let" | "const" | "var")
}

/// Whether a part is an assignment operator, simple or compound.
pub(super) fn is_assignment(part: &SyntaxNode) -> bool {
    text(part) == "=" || part.kind == "assignmentOperator"
}

/// Whether one of the parts has `token` as its text.
pub(super) fn has_token(inner: &[&SyntaxNode], token: &str) -> bool {
    inner.iter().any(|part| text(part) == token)
}

/// Whether a node carries a `var`, `let` or `const` modifier.
pub(super) fn modifies(node: &SyntaxNode) -> bool {
    first_of(&parts(node), "varModifier").is_some()
}

/// The identifier tokens a binding pattern binds, in source order.
pub(super) fn bindings(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_bindings(node, &mut found);
    found
}

fn collect_bindings<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if SKIPPED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == IDENTIFIER_TOKEN {
        found.push(node);
        return;
    }
    let inner = parts(node);
    if node.kind == "propertyAssignment" && has_token(&inner, ":") {
        collect_bindings(inner[inner.len() - 1], found);
        return;
    }
    for child in &node.children {
        collect_bindings(child, found);
    }
}

/// The parameter list of a function, outside its body.
pub(super) fn parameter_list(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if matches!(
        node.kind.as_str(),
        "parameterList" | "formalParameterList" | "arrowFunctionParameters"
    ) {
        return Some(node);
    }
    node.children
        .iter()
        .filter(|child| {
            !matches!(
                child.kind.as_str(),
                "functionBody" | "arrowFunctionBody" | "block"
            )
        })
        .find_map(parameter_list)
}

/// The variable names a body refers to, without property keys and member names.
pub(super) fn names_in(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_names(node, &mut found);
    found
}

fn collect_names<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if SKIPPED.contains(&node.kind.as_str()) || node.kind == "propertyName" {
        return;
    }
    if is_name(&node.kind) {
        found.extend(leaf_of(node));
        return;
    }
    let mut member_name = false;
    for child in &node.children {
        if member_name {
            member_name = false;
        } else if matches!(text(child).as_str(), "." | "?.") {
            member_name = true;
        } else {
            collect_names(child, found);
        }
    }
}
