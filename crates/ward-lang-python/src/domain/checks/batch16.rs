//! Statements that follow each other in one block: a value assigned and returned right away, and
//! the same list appended to in a row.
use super::batch14::parse_call;
use super::statements::body;
use super::helpers::{bare_name, is_token, of_kinds, unwrap_any};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, text};

/// The name a statement `name = value` assigns, when it is the only target.
pub(super) fn assigned_name(statement: &SyntaxNode) -> Option<String> {
    let [target, equals, _] = statement.children.as_slice() else { return None };
    (statement.kind == "expr_stmt" && is_token(equals, "=")).then(|| bare_name(target))?
}

/// The name a statement `return name` returns.
fn returned_name(statement: &SyntaxNode) -> Option<String> {
    let [keyword, value] = statement.children.as_slice() else { return None };
    (statement.kind == "return_stmt" && is_token(keyword, "return")).then(|| bare_name(value))?
}

/// Whether the function around the block declares `name` global or nonlocal, so the assignment
/// is a side effect and not a temporary.
pub(super) fn declared_outside(visit: &Visit<'_>, name: &str) -> bool {
    visit.ancestors.iter().rev().find(|a| a.kind == "funcdef").is_none_or(|function| {
        of_kinds(function, &["global_stmt", "nonlocal_stmt"])
            .iter()
            .any(|declaration| leaves(declaration.node).into_iter().any(|leaf| text(leaf) == name))
    })
}

/// A variable that is assigned a value and returned by the next statement of the same function.
#[must_use]
pub fn unnecessary_assign(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["block"])
        .iter()
        .flat_map(|visit| {
            body(visit.node)
                .windows(2)
                .filter(|pair| {
                    assigned_name(pair[0]).is_some_and(|name| {
                        returned_name(pair[1]).as_ref() == Some(&name) && !declared_outside(visit, &name)
                    })
                })
                .map(|pair| Hit::at(pair[0].span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The list a statement `name.append(value)` appends one value to.
fn appended_list(statement: &SyntaxNode) -> Option<String> {
    let call = parse_call(unwrap_any(statement))?;
    (call.path.len() == 2 && call.path[1] == "append" && call.arguments.len() == 1 && call.after.is_empty() && !call.awaited)
        .then(|| call.path[0].clone())
}

fn append_runs(statements: &[&SyntaxNode]) -> Vec<Hit> {
    let lists: Vec<Option<String>> = statements.iter().map(|s| appended_list(s)).collect();
    (0..statements.len().saturating_sub(1))
        .filter(|&at| lists[at].is_some() && lists[at] == lists[at + 1] && (at == 0 || lists[at - 1] != lists[at]))
        .map(|at| Hit::at(statements[at].span))
        .collect()
}

/// Two or more `name.append(value)` statements in a row on the same name.
#[must_use]
pub fn repeated_append(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["block", "file_input"])
        .iter()
        .flat_map(|visit| append_runs(&body(visit.node)))
        .collect()
}
