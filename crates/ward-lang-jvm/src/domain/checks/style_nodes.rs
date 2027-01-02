//! Navigation over the Java syntax tree that the style checks of this family share: operators,
//! calls on a receiver, the name of a written type and the type declarations of a file.
use crate::domain::checks::jnodes::kid;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

pub(super) const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// Whether a direct child is the token `kind`, written with its quotes, as in `'static'`.
pub(super) fn has_token(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|child| child.kind == kind)
}

/// The direct child token of kind `kind`.
pub(super) fn token<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The operator token of an expression `left op right`, with its operands.
pub(super) fn binary(
    expression: &SyntaxNode,
) -> Option<(&SyntaxNode, &SyntaxNode, &SyntaxNode)> {
    let [left, operator, right] = expression.children.as_slice() else {
        return None;
    };
    let operands = left.kind == "expression" && right.kind == "expression";
    (expression.kind == "expression" && operands && operator.children.is_empty())
        .then_some((left, operator, right))
}

/// The receiver and the call of an expression `receiver.call(...)`.
pub(super) fn call_on(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    let shaped = receiver.kind == "expression" && dot.kind == "'.'" && call.kind == "methodCall";
    (expression.kind == "expression" && shaped).then_some((receiver, call))
}

/// The receiver text, empty for a call without one, and the call of an expression.
pub(super) fn call_or_bare(expression: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    if let Some((receiver, call)) = call_on(expression) {
        return Some((text(receiver), call));
    }
    match expression.children.as_slice() {
        [only] if expression.kind == "expression" && only.kind == "methodCall" => Some((String::new(), only)),
        _ => None,
    }
}

/// The name of a method call.
pub(super) fn call_name(call: &SyntaxNode) -> String {
    kid(call, "identifier").map(text).unwrap_or_default()
}

/// The argument expressions of a method call.
pub(super) fn call_arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    kid(call, "arguments")
        .and_then(|arguments| kid(arguments, "expressionList"))
        .map(|list| list.children.iter().filter(|c| c.kind == "expression").collect())
        .unwrap_or_default()
}

/// The name a type is written with, without its type arguments and its `java.*` package.
pub(super) fn type_name(node: &SyntaxNode, packages: &[&str]) -> String {
    let written = text(node);
    let bare = written.split('<').next().unwrap_or_default();
    for package in packages {
        if let Some(rest) = bare.strip_prefix(package) {
            return rest.to_owned();
        }
    }
    bare.to_owned()
}

/// The type declarations of a file, outermost first.
pub(super) fn type_declarations(root: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(root, &|kind| TYPE_KINDS.contains(&kind))
}

/// The expression below parentheses, as `(a)` stands for `a`.
pub(super) fn unparenthesized(expression: &SyntaxNode) -> &SyntaxNode {
    let inner = kid(expression, "primary")
        .filter(|primary| has_token(primary, "'('"))
        .and_then(|primary| kid(primary, "expression"));
    inner.map_or(expression, unparenthesized)
}
