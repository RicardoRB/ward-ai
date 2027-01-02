//! `local-function-instead-of-lambda`: a local variable declared with a lambda or an anonymous
//! method and never assigned again in its block. A local function does the same and can call
//! itself. A variable of an expression-tree type is left out.

use crate::domain::syntax::tokens;
use crate::domain::modern::{single_variable, statement};
use crate::domain::syntax::{child, is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("local-function-instead-of-lambda", local_function_instead_of_lambda),
];

#[must_use]
pub fn local_function_instead_of_lambda(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "statement_list" {
        let declared = node.children.iter().map(statement).filter_map(lambda_variable);
        found.extend(declared.filter(|(name, _)| !node.children.iter().any(|c| assigns_anywhere(c, name))).map(|(_, at)| at));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The name and the place of a variable declared with a function expression.
fn lambda_variable(statement: &SyntaxNode) -> Option<(String, Span)> {
    if statement.kind != "declaration_statement" {
        return None;
    }
    let declaration = child(statement, "local_variable_declaration")?;
    let (name, declarator) = single_variable(statement)?;
    let initializer = child(declarator, "local_variable_initializer")?;
    let expression_tree = child(declaration, "local_variable_type").is_some_and(|t| text(t).contains("Expression<"));
    (is_function(initializer) && !expression_tree).then(|| (name, child(declarator, "identifier").map_or(declarator.span, |n| n.span)))
}

/// Whether the initializer is, through its wrappers, a lambda or an anonymous method.
fn is_function(initializer: &SyntaxNode) -> bool {
    let mut node = initializer;
    loop {
        if matches!(node.kind.as_str(), "lambda_expression" | "anonymous_method_expression") {
            return true;
        }
        match node.children.as_slice() {
            [only] => node = only,
            _ => return false,
        }
    }
}

/// Whether `name` is assigned, incremented or decremented anywhere under `node`.
fn assigns_anywhere(node: &SyntaxNode, name: &str) -> bool {
    let direct = is_assignment(node) && tokens(&node.children[0]) == [name];
    let stepped = node.children.len() == 2 && matches!(tokens(node).as_slice(), [a, b] if (a == name && (b == "++" || b == "--")) || (b == name && (a == "++" || a == "--")));
    direct || stepped || node.children.iter().any(|c| assigns_anywhere(c, name))
}
