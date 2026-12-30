//! The `any` values returned or assigned where the declared type does not take them. The function
//! result fact of a function or a variable says whether it does: it is `any` when the declared or
//! contextual type takes `any`, `unknown` when that cannot be told, and another type when it does
//! not.

use super::operands::is_any_value;
use super::{SEQUENCE, children, is_untyped};
use crate::domain::checks::lint::text::{
    TYPED_DECLARATION_PARTS, children_of, last, nodes_of, text_of,
};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The nodes that declare a function or a variable. The checks of returns and of assignments ask
/// about all of them, so that one run over the unit answers both.
pub(super) const DECLARING: [&str; 7] = [
    "arrowFunctionDeclaration",
    "anonymousFunction",
    "functionDeclaration",
    "propertyMemberDeclaration",
    "generatorMethod",
    "getAccessor",
    VARIABLE,
];

/// The node that declares a variable.
const VARIABLE: &str = "variableDeclaration";

/// Whether the declared type of `node` may take `any`, as the facts say it; none when they do not.
fn takes_any(types: &UnitTypeFacts, node: &SyntaxNode) -> Option<bool> {
    types.function_result(&node.span).map(is_untyped)
}

/// Whether a written annotation is `any` or `unknown`.
fn writes_untyped(annotation: Option<&&SyntaxNode>) -> bool {
    annotation.is_some_and(|annotation| matches!(text_of(annotation).replace(':', "").trim(), "any" | "unknown"))
}

/// Whether the returns of a function node are intentional, whatever they return.
fn declares_untyped_return(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    takes_any(types, node).unwrap_or_else(|| {
        let owner = children_of(node, "callSignature").into_iter().next().unwrap_or(node);
        writes_untyped(children_of(owner, "typeAnnotation").first())
    })
}

fn is_function_node(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "arrowFunctionDeclaration" | "anonymousFunction" | "generatorMethod" | "getAccessor")
        || !children_of(node, "callSignature").is_empty()
}

fn collect_returns<'a>(types: &UnitTypeFacts, node: &'a SyntaxNode, exempt: bool, found: &mut Vec<&'a SyntaxNode>) {
    let exempt = if is_function_node(node) { declares_untyped_return(types, node) } else { exempt };
    if node.kind == "returnStatement" && !exempt {
        found.extend(children(node, SEQUENCE).filter(|value| is_any_value(types, value)));
    }
    for child in &node.children {
        collect_returns(types, child, exempt, found);
    }
}

/// The `any` values returned by a function whose result does not take them.
pub(super) fn returns<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect_returns(types, root, false, &mut found);
    found
}

/// The `any` initializers of the variables whose declared type does not take them.
pub(super) fn declarations<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    nodes_of(root, VARIABLE)
        .into_iter()
        .filter_map(|declaration| {
            let annotations = children_of(declaration, "typeAnnotation");
            let typed = annotations.len() == 1
                && declaration.children.len() == TYPED_DECLARATION_PARTS
                && !takes_any(types, declaration).unwrap_or_else(|| writes_untyped(annotations.first()));
            last(declaration).filter(|init| typed && is_any_value(types, init))
        })
        .collect()
}
