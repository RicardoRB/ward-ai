//! Loops that build a set, a list or a dictionary one item at a time.
use crate::domain::syntax::{ASSIGNMENT_PARTS, FOR_STMT_PARTS, IF_STMT_PARTS};
use super::containers::{Held, held};
use super::helpers::{bare_name, of_kinds, unwrap_any};
use super::name_table::NameTable;
use std::collections::HashMap;
use super::support::Hit;
use super::statement_readers::{is_token, statement_lists, core, sole_statement, method_call, receiver_text, MethodCall};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// A `for` loop whose body is one statement, or one `if` without `else` around one statement.
struct SimpleLoop<'t> {
    node: &'t SyntaxNode,
    names: Vec<String>,
    statement: &'t SyntaxNode,
    conditional: bool,
}

fn simple_loops(root: &SyntaxNode) -> Vec<SimpleLoop<'_>> {
    of_kinds(root, &["for_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let node = visit.node;
            if node.children.len() != FOR_STMT_PARTS {
                return None;
            }
            let mut statement = core(sole_statement(&node.children[5])?);
            let mut conditional = false;
            if statement.kind == "if_stmt" && statement.children.len() == IF_STMT_PARTS {
                statement = core(sole_statement(&statement.children[3])?);
                conditional = true;
            }
            let names = leaves(&node.children[1]).into_iter().filter(|l| l.kind == "NAME").map(text).collect();
            Some(SimpleLoop { node, names, statement, conditional })
        })
        .collect()
}

/// The loops whose one statement is `receiver.method(<the loop variable>)` for one of `methods`.
fn loops_calling<'t>(root: &'t SyntaxNode, methods: &[&str], conditional: bool) -> Vec<(&'t SyntaxNode, String)> {
    simple_loops(root)
        .into_iter()
        .filter(|l| l.conditional == conditional && l.names.len() == 1)
        .filter_map(|l| {
            let call = method_call(l.statement)?;
            let [argument] = call.arguments.as_slice() else { return None };
            let own = text(argument) == l.names[0] && receiver_text(&call) != l.names[0];
            (methods.contains(&call.method.as_str()) && own).then_some((l.node, call.method))
        })
        .collect()
}

/// A loop that adds each item to a set one by one.
#[must_use]
pub fn for_loop_set_mutations(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["add", "discard"], false)
        .into_iter()
        .map(|(node, method)| Hit::with(node.span, if method == "add" { "update" } else { "difference_update" }))
        .collect()
}

/// A loop that writes each item to a file one by one.
#[must_use]
pub fn for_loop_writes(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["write"], false).into_iter().map(|(node, _)| Hit::at(node.span)).collect()
}

/// A loop that appends each item of an iterable to a list unchanged. `list()` cannot consume an
/// asynchronous iterator, so an `async for` is left alone, and `append` is the method of many
/// classes, so the receiver must be proven a list.
#[must_use]
pub fn manual_list_copy(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let ancestors: HashMap<usize, Vec<&SyntaxNode>> = of_kinds(root, &["for_stmt"])
        .into_iter()
        .map(|visit| (visit.node.span.start_offset(), visit.ancestors))
        .collect();
    let candidates: Vec<(SimpleLoop<'_>, MethodCall<'_>)> = simple_loops(root)
        .into_iter()
        .filter(|l| !is_async(&ancestors[&l.node.span.start_offset()]))
        .filter_map(|l| appends_own_item(&l).map(|call| (l, call)))
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let table = NameTable::of(root);
    candidates
        .into_iter()
        .filter(|(l, call)| held(&table, &ancestors[&l.node.span.start_offset()], &call.receiver) == Held::List)
        .map(|(l, _)| Hit::at(l.node.span))
        .collect()
}

fn is_async(around: &[&SyntaxNode]) -> bool {
    around.last().is_some_and(|parent| parent.kind == "async_stmt")
}

/// The `append` call of an unconditional loop that passes it the loop variable unchanged.
fn appends_own_item<'t>(found: &SimpleLoop<'t>) -> Option<MethodCall<'t>> {
    if found.conditional || found.names.len() != 1 {
        return None;
    }
    let call = method_call(found.statement)?;
    let [argument] = call.arguments.as_slice() else { return None };
    let own = text(argument) == found.names[0] && receiver_text(&call) != found.names[0];
    (own && call.method == "append").then_some(call)
}

/// A loop that appends a changed or filtered item to a list.
#[must_use]
pub fn manual_list_comprehension(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    simple_loops(root)
        .into_iter()
        .filter_map(|l| {
            let call = method_call(l.statement)?;
            // `groups[key].append(item)` fills one list of many; a comprehension cannot write it.
            let into_item = call.receiver.iter().any(|part| text(part).starts_with('['));
            let [argument] = call.arguments.as_slice() else { return None };
            let keyword = argument.kind == "argument" && argument.children.len() == ASSIGNMENT_PARTS;
            let own = text(argument) == l.names.join(",");
            let wanted = if l.conditional { l.names.len() == 1 && own && receiver_text(&call) != l.names[0] } else { !keyword && !own };
            (call.method == "append" && !into_item && wanted).then_some(l.node.span)
        })
        .map(Hit::at)
        .collect()
}

/// A loop that stores each item under a key in a dictionary.
#[must_use]
pub fn manual_dict_comprehension(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    simple_loops(root)
        .into_iter()
        .filter(|l| l.statement.kind == "expr_stmt" && l.statement.children.len() == ASSIGNMENT_PARTS && is_token(&l.statement.children[1], "="))
        .filter(|l| {
            let target = unwrap_any(&l.statement.children[0]);
            let [receiver, index] = target.children.as_slice() else { return false };
            let keyed = leaves(index).into_iter().any(|leaf| leaf.kind == "NAME" && l.names.contains(&text(leaf)));
            // A loop over the dictionary it writes updates it in place; a comprehension would build another one.
            let walked = |name: &String| leaves(&l.node.children[3]).first().is_some_and(|leaf| text(leaf) == *name);
            target.kind == "atom_expr"
                && index.kind == "trailer"
                && is_token(&index.children[0], "[")
                && bare_name(receiver).is_some_and(|name| !l.names.contains(&name) && !walked(&name))
                && keyed
        })
        .map(|l| Hit::at(l.node.span))
        .collect()
}

/// `name = {}` followed at once by a store of a key into the same dictionary.
#[must_use]
pub fn dict_init_mutate(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    statement_lists(root)
        .into_iter()
        .flat_map(|list| {
            list.windows(2)
                .filter_map(|pair| {
                    let (first, second) = (core(pair[0]), core(pair[1]));
                    let [target, equals, value] = first.children.as_slice() else { return None };
                    let name = bare_name(target)?;
                    let assigned = first.kind == "expr_stmt" && is_token(equals, "=") && text(value) == "{}";
                    let [store, store_equals, _] = second.children.as_slice() else { return None };
                    let keyed = unwrap_any(store);
                    let [receiver, index] = keyed.children.as_slice() else { return None };
                    let stores = second.kind == "expr_stmt"
                        && is_token(store_equals, "=")
                        && keyed.kind == "atom_expr"
                        && is_token(&index.children[0], "[")
                        && bare_name(receiver).as_deref() == Some(name.as_str());
                    (assigned && stores).then(|| Hit::at(first.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
