//! Modern-syntax rules that compare a local declaration with the statement right after it: an object
//! initializer for the assignments that follow `new`, and an inline `out` variable. Each function
//! lists the spans to report.

use crate::domain::syntax::{child, children, has_token, is_assignment, name_text, sole_descendant, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("object-initializer", object_initializer),
    ("inline-out-variable", inline_out_variable),
];

/// Every pair of neighbouring children, at any depth under `node`, without their statement wrappers.
pub(crate) fn pairs<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, &'a SyntaxNode)>) {
    found.extend(node.children.windows(2).map(|pair| (statement(&pair[0]), statement(&pair[1]))));
    node.children.iter().for_each(|c| pairs(c, found));
}

/// A statement without the single-child wrappers that only name its group.
pub(crate) fn statement(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if matches!(node.kind.as_str(), "statement" | "embedded_statement" | "selection_statement" | "jump_statement") => {
            statement(only)
        }
        _ => node,
    }
}

/// The statements a statement or block holds: the block's own, or the statement itself.
pub(crate) fn statements_of(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let node = statement(node);
    match node.kind.as_str() {
        "block" => children(node, "statement_list").flat_map(|list| list.children.iter()).map(statement).collect(),
        _ => vec![node],
    }
}

/// The name and the declarator of a declaration statement that declares one variable.
pub(crate) fn single_variable(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let declaration = child(node, "local_variable_declaration")?;
    let mut declarators = children(declaration, "local_variable_declarator");
    let declarator = declarators.next().filter(|_| declarators.next().is_none())?;
    Some((name_text(declarator), declarator))
}

pub(crate) fn mentions(node: &SyntaxNode, name: &str) -> bool {
    (node.kind == "identifier" && text(node) == name) || node.children.iter().any(|c| mentions(c, name))
}

/// The members assigned through `name` in `statement`: `name.Member = value` with a value that does not
/// read the variable.
fn assigns_member(statement: &SyntaxNode, name: &str) -> bool {
    let Some(assignment) = child(statement, "statement_expression")
        .and_then(|e| sole_descendant(e, "expression"))
        .filter(|e| is_assignment(e))
    else {
        return false;
    };
    let Some(target) = sole_descendant(&assignment.children[0], "primary_expression") else {
        return false;
    };
    let [owner, dot, _member] = target.children.as_slice() else {
        return false;
    };
    dot.fields.get("text").is_some_and(|t| t == ".")
        && sole_descendant(owner, "simple_name").is_some_and(|n| name_text(n) == name)
        && !mentions(&assignment.children[2], name)
}

/// Declarations of `T x = new T(...);` whose next statement assigns `x.Member`.
#[must_use]
pub fn object_initializer(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    pairs(root, &mut found);
    found
        .into_iter()
        .filter(|(first, next)| {
            first.kind == "declaration_statement"
                && !is_dynamic(first)
                && single_variable(first).is_some_and(|(name, declarator)| {
                    plain_creation(declarator) && assigns_member(next, &name)
                })
        })
        .map(|(first, _)| first.span)
        .collect()
}

/// Whether the variable is declared `dynamic`, whose members an initializer cannot set.
fn is_dynamic(declaration_statement: &SyntaxNode) -> bool {
    child(declaration_statement, "local_variable_declaration")
        .and_then(|d| child(d, "local_variable_type"))
        .is_some_and(|t| text(t) == "dynamic")
}

/// Whether the declarator is initialised by `new T(...)` with no initializer.
fn plain_creation(declarator: &SyntaxNode) -> bool {
    child(declarator, "local_variable_initializer")
        .and_then(|init| sole_descendant(init, "object_creation_expression"))
        .is_some_and(|creation| child(creation, "object_initializer").is_none())
}

/// Whether `node` passes `name` as an `out` argument, outside lambdas and local functions.
fn passes_out(node: &SyntaxNode, name: &str) -> bool {
    match node.kind.as_str() {
        "lambda_expression" | "anonymous_method_expression" | "local_function_declaration" => false,
        "argument_value" if has_token(node, "out") => {
            child(node, "variable_reference").is_some_and(|r| text(r) == name)
        }
        _ => node.children.iter().any(|c| passes_out(c, name)),
    }
}

/// The part of the next statement whose `out` variables stay in the scope of the declaration: the
/// whole of an expression, a declaration or a return, and the condition of an `if`.
fn leaking_part(next: &SyntaxNode) -> Option<&SyntaxNode> {
    match next.kind.as_str() {
        "expression_statement" | "declaration_statement" | "return_statement" => Some(next),
        "if_statement" => child(next, "boolean_expression"),
        _ => None,
    }
}

/// Declarations of `T x;` whose next statement passes `out x`.
#[must_use]
pub fn inline_out_variable(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    pairs(root, &mut found);
    found
        .into_iter()
        .filter(|(first, next)| {
            first.kind == "declaration_statement"
                && single_variable(first).is_some_and(|(name, declarator)| {
                    child(declarator, "local_variable_initializer").is_none()
                        && leaking_part(next).is_some_and(|part| passes_out(part, &name))
                })
        })
        .map(|(first, _)| first.span)
        .collect()
}
