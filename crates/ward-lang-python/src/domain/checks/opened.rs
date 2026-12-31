//! An `open` call that a later `with` enters, which closes the file as one written in the `with`
//! would.
use super::bodies::own_scope;
use super::helpers::{bare_name, of_kinds};
use super::returns::statement_leaves;
use super::scope_names::sites;
use crate::domain::syntax::{tokens, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// Whether the call is assigned to a name, directly or as a branch of a conditional expression,
/// that a `with` enters on every path that leaves the assignment, before anything else reads or
/// rebinds it and before anything runs that could raise.
pub(super) fn entered_later(root: &SyntaxNode, ancestors: &[&SyntaxNode], call: &SyntaxNode) -> bool {
    let Some(statement) = ancestors.iter().rev().find(|a| a.kind == "expr_stmt").copied() else {
        return false;
    };
    let [target, equals, value] = statement.children.as_slice() else {
        return false;
    };
    let value = unwrap(value);
    let branches = [value.children.first(), value.children.last()];
    let direct = value.span == call.span
        || (value.kind == "test" && branches.into_iter().flatten().any(|b| unwrap(b).span == call.span));
    let Some(name) = bare_name(target).filter(|_| direct && text(equals) == "=") else {
        return false;
    };
    let scope = ancestors.iter().rev().find(|a| a.kind == "funcdef").copied().unwrap_or(root);
    reached(ancestors, statement, &name)
        .is_some_and(|entry| untouched(scope, ancestors, statement, &name, statement.span.end_offset()..entry))
}

/// Where the `with` that enters `name` starts, when every path from `statement` gets there through
/// plain statements alone.
fn reached(ancestors: &[&SyntaxNode], statement: &SyntaxNode, name: &str) -> Option<usize> {
    let mut at = statement.span.start_offset();
    for (depth, block) in ancestors.iter().enumerate().rev() {
        if !matches!(block.kind.as_str(), "block" | "file_input") {
            continue;
        }
        let statements = statement_leaves(block);
        let own = statements.iter().position(|s| s.span.start_offset() <= at && at < s.span.end_offset())?;
        for later in &statements[own + 1..] {
            if let Some(entry) = entry_of(later, name) {
                return Some(entry);
            }
            if !is_plain(later) {
                return None;
            }
        }
        // the end of the block: only a branch of an `if`, or the body of a `try` with handlers
        // alone, goes on with what follows the whole statement
        let owner = ancestors[..depth].iter().rev().find(|a| !matches!(a.kind.as_str(), "stmt" | "compound_stmt"))?;
        let goes_on = owner.kind == "if_stmt" || (owner.kind == "try_stmt" && tried_only(owner, block));
        if !goes_on {
            return None;
        }
        at = owner.span.start_offset();
    }
    None
}

/// Whether `block` is the body of a `try` that has no `else` and no `finally`.
fn tried_only(statement: &SyntaxNode, block: &SyntaxNode) -> bool {
    let first = statement.children.iter().find(|c| c.kind == "block");
    first.is_some_and(|body| std::ptr::eq(body, block))
        && !statement.children.iter().any(|c| matches!(text(c).as_str(), "else" | "finally"))
}

/// Where `statement` enters `name`: it is a `with` of it, or a `try` whose body starts with one.
fn entry_of(statement: &SyntaxNode, name: &str) -> Option<usize> {
    match statement.kind.as_str() {
        "with_stmt" => {
            let item = statement.children.iter().find(|c| c.kind == "with_item");
            let entered = item.map(|item| item.children.first().unwrap_or(item));
            entered.filter(|entered| text(entered) == name).map(|entered| entered.span.start_offset())
        }
        "async_stmt" => statement.children.last().and_then(|with| entry_of(with, name)),
        "try_stmt" => {
            let body = statement.children.iter().find(|c| c.kind == "block")?;
            entry_of(statement_leaves(body).first()?, name)
        }
        _ => None,
    }
}

/// A statement that cannot raise or leave: `pass`, a docstring, a `global` declaration, or names
/// that get names and literals.
fn is_plain(statement: &SyntaxNode) -> bool {
    match statement.kind.as_str() {
        "pass_stmt" | "global_stmt" | "nonlocal_stmt" => true,
        "expr_stmt" => {
            let [target, equals, value] = statement.children.as_slice() else { return false };
            text(equals) == "=" && assigns_safely(target, value) && is_literal(value)
        }
        // defining a function runs nothing unless a default or an annotation calls
        "funcdef" => statement.children.iter().filter(|c| c.kind == "parameters").all(|p| of_kinds(p, &["atom_expr"]).is_empty()),
        _ => matches!(text(statement).as_str(), "pass") || is_string(statement),
    }
}

/// One name, or names that get as many values written out: unpacking another value can raise.
fn assigns_safely(target: &SyntaxNode, value: &SyntaxNode) -> bool {
    let value = unwrap(value);
    bare_name(target).is_some()
        || (matches!(value.kind.as_str(), "testlist" | "testlist_star_expr")
            && value.children.len() == target.children.len()
            && is_literal(target))
}

fn is_string(node: &SyntaxNode) -> bool {
    let node = unwrap(node);
    node.kind == "STRING" && !text(node).starts_with(['f', 'F'])
}

fn is_literal(value: &SyntaxNode) -> bool {
    tokens(value).iter().all(|token| {
        let written = text(token);
        let word = token.kind == "NAME" || token.kind == "NUMBER";
        let string = token.kind == "STRING" && !written.starts_with(['f', 'F']);
        word || string || matches!(written.as_str(), "True" | "False" | "None" | "[" | "]" | "(" | ")" | "{" | "}" | "," | ":" | "-")
    }) && !tokens(value).windows(2).any(|pair| {
        // a name before a bracket is a call or an index
        pair[0].kind == "NAME" && matches!(text(pair[1]).as_str(), "(" | "[")
    })
}

/// Whether nothing in the range names the value, apart from keyword names and the assignments of
/// the other branches of an `if` that holds the statement.
fn untouched(
    scope: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    statement: &SyntaxNode,
    name: &str,
    range: std::ops::Range<usize>,
) -> bool {
    let others: Vec<std::ops::Range<usize>> = ancestors
        .iter()
        .filter(|a| a.kind == "if_stmt")
        .flat_map(|branching| branching.children.iter().filter(|c| c.kind == "block"))
        .map(|block| {
            let statements = statement_leaves(block);
            let start = statements.first().map_or(0, |s| s.span.start_offset());
            start..statements.last().map_or(0, |s| s.span.end_offset())
        })
        .filter(|block| !block.contains(&statement.span.start_offset()))
        .collect();
    let rebinding: Vec<usize> = sites(scope, name)
        .into_iter()
        .filter(|site| site.kind == "expr_stmt" && others.iter().any(|o| o.contains(&site.span.start_offset())))
        .filter_map(|site| site.children.first().map(|target| target.span.start_offset()))
        .collect();
    let keywords = keyword_names(scope);
    let all = tokens(scope);
    all.iter().enumerate().all(|(at, token)| {
        let start = token.span.start_offset();
        !range.contains(&start)
            || text(token) != name
            || (at > 0 && text(all[at - 1]) == ".")
            || rebinding.contains(&start)
            || keywords.contains(&start)
    })
}

/// Where the names of keyword arguments start: they read nothing.
fn keyword_names(scope: &SyntaxNode) -> Vec<usize> {
    own_scope(scope, &["argument"])
        .into_iter()
        .filter(|argument| argument.children.get(1).is_some_and(|equals| text(equals) == "="))
        .filter_map(|argument| argument.children.first().map(|name| name.span.start_offset()))
        .collect()
}
