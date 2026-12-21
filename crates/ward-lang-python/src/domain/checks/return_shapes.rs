//! Returns that say nothing, mixed returns, and loops that return a boolean where `any` or `all` states it.
use crate::domain::syntax::{FOR_STMT_PARTS, IF_STMT_PARTS};
use super::bodies::own_scope;
use super::helpers::of_kinds;
use super::support::Hit;
use super::statement_readers::{statement_lists, core, sole_statement, is_generator, returned, is_none};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// An explicit `return None` in a function that returns nothing else.
#[must_use]
pub fn unnecessary_return_none(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| !is_generator(function.node))
        .flat_map(|function| {
            let returns = own_scope(function.node, &["return_stmt"]);
            let valued = returns.iter().any(|r| returned(r).is_some_and(|value| !is_none(value)));
            let explicit: Vec<Hit> =
                returns.iter().filter(|r| returned(r).is_some_and(is_none)).map(|r| Hit::at(r.span)).collect();
            if valued { Vec::new() } else { explicit }
        })
        .collect()
}

/// A bare `return` in a function that returns a value elsewhere.
#[must_use]
pub fn implicit_return_value(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| !is_generator(function.node))
        .flat_map(|function| {
            let returns = own_scope(function.node, &["return_stmt"]);
            let valued = returns.iter().any(|r| returned(r).is_some_and(|value| !is_none(value)));
            let bare: Vec<Hit> = returns.iter().filter(|r| returned(r).is_none()).map(|r| Hit::at(r.span)).collect();
            if valued { bare } else { Vec::new() }
        })
        .collect()
}

fn bool_return(statement: &SyntaxNode) -> Option<bool> {
    let node = core(statement);
    if node.kind != "return_stmt" {
        return None;
    }
    match text(returned(node)?).as_str() {
        "True" => Some(true),
        "False" => Some(false),
        _ => None,
    }
}

/// The boolean that `for x in y: if c: return B` returns inside the loop.
fn loop_returns(node: &SyntaxNode) -> Option<bool> {
    if node.kind != "for_stmt" || node.children.len() != FOR_STMT_PARTS {
        return None;
    }
    let branch = core(sole_statement(&node.children[5])?);
    if branch.kind != "if_stmt" || branch.children.len() != IF_STMT_PARTS {
        return None;
    }
    bool_return(sole_statement(&branch.children[3])?)
}

/// A loop that returns one boolean when a condition holds, followed by the other boolean, which
/// `any` or `all` states.
#[must_use]
pub fn reimplemented_builtin(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    statement_lists(root)
        .into_iter()
        .flat_map(|list| {
            list.windows(2)
                .filter_map(|pair| {
                    let node = core(pair[0]);
                    let inside = loop_returns(node)?;
                    (bool_return(pair[1]) == Some(!inside)).then(|| Hit::with(node.span, if inside { "any" } else { "all" }))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
