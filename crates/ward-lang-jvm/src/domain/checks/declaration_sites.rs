//! Which declaration a simple name stands for at a node of the syntax tree.
use crate::domain::checks::jnodes::kids;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::text;

const IDENTIFIER: &str = "identifier";
const DECLARATOR_ID: &str = "variableDeclaratorId";

/// The span of the local variable or parameter that `name` stands for at `node`, whose ancestors
/// are `ancestors`, the root first. `None` when no method, lambda or block declares the name there,
/// so it is a field.
#[must_use]
pub fn local_declaration(name: &str, ancestors: &[&SyntaxNode], node: &SyntaxNode) -> Option<Span> {
    let mut child = node;
    for &ancestor in ancestors.iter().rev() {
        if ancestor.kind == "classBody" {
            return None;
        }
        if let Some(found) = declared_by(ancestor, child, name) {
            return Some(found);
        }
        child = ancestor;
    }
    None
}

/// The declaration of `name` that `scope` gives to its part `child`.
pub(super) fn declared_by(scope: &SyntaxNode, child: &SyntaxNode, name: &str) -> Option<Span> {
    let ids = match scope.kind.as_str() {
        "methodDeclaration" | "constructorDeclaration" | "interfaceCommonBodyDeclaration" => {
            scope.child("formalParameters").map_or_else(Vec::new, parameter_ids)
        }
        "lambdaExpression" => scope.child("lambdaParameters").map_or_else(Vec::new, parameter_ids),
        "catchClause" => kids(scope, IDENTIFIER),
        "statement" => header_ids(scope),
        "block" | "switchBlockStatementGroup" | "switchRuleOutcome" => scope
            .children
            .iter()
            .take_while(|sibling| sibling.span != child.span)
            .filter_map(|sibling| sibling.child("localVariableDeclaration"))
            .flat_map(declared_ids)
            .collect(),
        _ => return None,
    };
    ids.into_iter().find(|id| text(id) == name).map(|id| id.span)
}

fn parameter_ids(list: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in &list.children {
        match part.kind.as_str() {
            IDENTIFIER | DECLARATOR_ID => found.push(part),
            "formalParameterList" | "formalParameter" | "lastFormalParameter" => {
                found.extend(parameter_ids(part));
            }
            _ => {}
        }
    }
    found
}

/// The names of a local variable declaration, written with a type or with `var`.
fn declared_ids(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    let typed = declaration.child("variableDeclarators")
        .into_iter()
        .flat_map(|list| kids(list, "variableDeclarator"))
        .filter_map(|declarator| declarator.child(DECLARATOR_ID));
    kids(declaration, IDENTIFIER).into_iter().chain(typed).collect()
}

/// The names a `for` header or the resources of a `try` declare for the statement.
fn header_ids(statement: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    if let Some(control) = statement.child("forControl") {
        if let Some(each) = control.child("enhancedForControl") {
            found.extend(kids(each, DECLARATOR_ID));
            found.extend(kids(each, IDENTIFIER));
        }
        if let Some(first) = control.child("forInit").and_then(|init| init.child("localVariableDeclaration")) {
            found.extend(declared_ids(first));
        }
    }
    let resources = statement.child("resourceSpecification").and_then(|spec| spec.child("resources"));
    for resource in resources.into_iter().flat_map(|list| kids(list, "resource")) {
        found.extend(kids(resource, IDENTIFIER));
        found.extend(kids(resource, DECLARATOR_ID));
    }
    found
}
