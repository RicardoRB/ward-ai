//! Loops that build a set, a list or a dictionary one item at a time.
use crate::domain::syntax::{ASSIGNMENT_PARTS, FOR_STMT_PARTS, IF_STMT_PARTS};
use super::comprehension_scope::{LoopParts, fits_comprehension};
use super::containers::{Held, held};
use super::created_collections::{Collection, appended_to, created_here};
use super::read_after::read_after;
use super::loop_index::FileIndex;
use super::helpers::{bare_name, of_kinds, token_leaves, unwrap_any};
use super::name_table::NameTable;
use super::support::Hit;
use super::statement_readers::{is_token, statement_lists, core, sole_statement, method_call, receiver_text, MethodCall};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ScopeView, leaves, text};

/// A `for` loop whose body is one statement, or one `if` without `else` around one statement.
struct SimpleLoop<'t> {
    node: &'t SyntaxNode,
    /// The nodes above the loop, root first.
    ancestors: Vec<&'t SyntaxNode>,
    names: Vec<String>,
    statement: &'t SyntaxNode,
    /// The test of the `if` around the statement.
    condition: Option<&'t SyntaxNode>,
}

impl<'t> SimpleLoop<'t> {
    fn parts<'a>(&'a self, index: &FileIndex<'_>, collection: &'a str, evaluated: Vec<&'t SyntaxNode>) -> LoopParts<'a, 't> {
        let scope = index.scope_around(&self.ancestors);
        let evaluated = evaluated.into_iter().chain(self.condition).collect();
        LoopParts { scope, loop_node: self.node, iterable: &self.node.children[3], evaluated, collection, variables: &self.names }
    }

    /// Whether a loop variable is read once the loop is done, which a comprehension would not allow.
    fn variable_read_later(&self, index: &FileIndex<'_>) -> bool {
        read_after(index, &self.ancestors, self.node, &self.names)
    }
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
            let mut condition = None;
            if statement.kind == "if_stmt" && statement.children.len() == IF_STMT_PARTS {
                condition = Some(&statement.children[1]);
                statement = core(sole_statement(&statement.children[3])?);
            }
            let names = leaves(&node.children[1]).into_iter().filter(|l| l.kind == "NAME").map(text).collect();
            Some(SimpleLoop { node, ancestors: visit.ancestors, names, statement, condition })
        })
        .collect()
}

/// The loops whose one statement is `receiver.method(<the loop variable>)` for one of `methods`.
fn loops_calling<'t>(root: &'t SyntaxNode, methods: &[&str]) -> Vec<(SimpleLoop<'t>, MethodCall<'t>)> {
    simple_loops(root)
        .into_iter()
        .filter(|l| l.condition.is_none() && l.names.len() == 1)
        .filter_map(|l| {
            let call = method_call(l.statement)?;
            let [argument] = call.arguments.as_slice() else { return None };
            let own = text(argument) == l.names[0] && receiver_text(&call) != l.names[0];
            (methods.contains(&call.method.as_str()) && own).then_some((l, call))
        })
        .collect()
}

/// A loop that adds each item to a set one by one.
#[must_use]
pub fn for_loop_set_mutations(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["add", "discard"])
        .into_iter()
        .map(|(l, call)| Hit::with(l.node.span, if call.method == "add" { "update" } else { "difference_update" }))
        .collect()
}

/// A loop that writes each item to a file one by one.
#[must_use]
pub fn for_loop_writes(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["write"]).into_iter().map(|(l, _)| Hit::at(l.node.span)).collect()
}

/// A loop that appends each item of an iterable to a list unchanged. `list()` cannot consume an
/// asynchronous iterator, so an `async for` is left alone, and `append` is the method of many
/// classes, so the receiver must be proven a list.
#[must_use]
pub fn manual_list_copy(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let mut loops = loops_calling(root, &["append"]);
    loops.retain(|(l, _)| !is_async(&l.ancestors));
    if loops.is_empty() {
        return Vec::new();
    }
    let table = NameTable::of(root);
    loops.retain(|(l, call)| held(&table, &l.ancestors, &call.receiver) == Held::List);
    if loops.is_empty() {
        return Vec::new();
    }
    let index = FileIndex::new(root, view.scopes());
    loops.into_iter().filter(|(l, _)| !l.variable_read_later(&index)).map(|(l, _)| Hit::at(l.node.span)).collect()
}

fn is_async(around: &[&SyntaxNode]) -> bool {
    around.last().is_some_and(|parent| parent.kind == "async_stmt")
}

/// A loop that appends a changed or filtered item to a list the scope creates.
#[must_use]
pub fn manual_list_comprehension(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    loops_fitting(root, view, list_comprehension_fits)
}

/// The loops that `fits` accepts; the file is indexed once, and only when it has such loops.
fn loops_fitting(root: &SyntaxNode, view: &ScopeView, fits: fn(&FileIndex<'_>, &SimpleLoop<'_>) -> bool) -> Vec<Hit> {
    let loops = simple_loops(root);
    if loops.is_empty() {
        return Vec::new();
    }
    let index = FileIndex::new(root, view.scopes());
    loops.into_iter().filter(|l| fits(&index, l)).map(|l| Hit::at(l.node.span)).collect()
}

fn list_comprehension_fits(index: &FileIndex<'_>, l: &SimpleLoop<'_>) -> bool {
    let Some(call) = method_call(l.statement) else { return false };
    // `groups[key].append(item)` or `self.items.append(item)` fills a list that someone else holds.
    let Some(filled) = appended_to(l.statement) else { return false };
    let [argument] = call.arguments.as_slice() else { return false };
    let keyword = argument.kind == "argument" && argument.children.len() == ASSIGNMENT_PARTS;
    // `append(*items)` adds several items, which no element of a comprehension can.
    let starred = token_leaves(argument).next().is_some_and(|first| is_token(first, "*"));
    let own = text(argument) == l.names.join(",");
    let wanted = match l.condition {
        Some(_) => l.names.len() == 1 && own && receiver_text(&call) != l.names[0],
        None => !keyword && !own && !starred,
    };
    call.method == "append"
        && wanted
        && created_here(&l.ancestors, l.node, &filled, Collection::List)
        && fits_comprehension(index, &l.parts(index, &filled, vec![argument]))
        && !l.variable_read_later(index)
}

/// A loop that stores each item under a key in a dictionary the scope creates.
#[must_use]
pub fn manual_dict_comprehension(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    loops_fitting(root, view, dict_comprehension_fits)
}

fn dict_comprehension_fits(file: &FileIndex<'_>, l: &SimpleLoop<'_>) -> bool {
    let parts = &l.statement.children;
    if l.statement.kind != "expr_stmt" || parts.len() != ASSIGNMENT_PARTS || !is_token(&parts[1], "=") {
        return false;
    }
    let target = unwrap_any(&parts[0]);
    let [receiver, index] = target.children.as_slice() else { return false };
    let keyed = leaves(index).into_iter().any(|leaf| leaf.kind == "NAME" && l.names.contains(&text(leaf)));
    let subscripted = target.kind == "atom_expr" && index.kind == "trailer" && is_token(&index.children[0], "[");
    let Some(name) = bare_name(receiver) else { return false };
    // A loop over the dictionary it writes reads it, so it is left out with every other such read.
    subscripted
        && keyed
        && !l.names.contains(&name)
        && created_here(&l.ancestors, l.node, &name, Collection::Dict)
        && fits_comprehension(file, &l.parts(file, &name, vec![index, &parts[2]]))
        && !l.variable_read_later(file)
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
