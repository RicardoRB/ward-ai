//! The lambdas that a call runs before it returns: the `key` of `max`, `min`, `sorted`,
//! `list.sort`, `heapq.nlargest` and `heapq.nsmallest`. Such a lambda never outlives the
//! iteration that defines it, so it does not close over the loop variable.
//!
//! `heapq.merge` and `itertools.groupby` call their key while the caller consumes the result, so
//! their lambdas are not listed.
use crate::domain::syntax::ASSIGNMENT_PARTS;
use crate::domain::summary::origins::Origins;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

/// Callees whose `key` is called before the call returns, and the position of that parameter
/// when it may also be given positionally.
const EAGER: [(&str, Option<usize>); 5] = [
    ("max", None),
    ("min", None),
    ("sorted", None),
    ("heapq.nlargest", Some(2)),
    ("heapq.nsmallest", Some(2)),
];
const BUILTINS: [&str; 3] = ["max", "min", "sorted"];

/// The spans of the lambdas of `root` that an eager call takes as its `key`.
pub fn eager_key_lambdas(root: &SyntaxNode) -> Vec<Span> {
    let origins = Origins::of(root);
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "atom_expr") {
        let parts = &visit.node.children;
        for (at, part) in parts.iter().enumerate() {
            if part.kind == "trailer" && text(&part.children[0]) == "(" && at > 0 {
                found.extend(key_of(&parts[..at], part, &origins));
            }
        }
    }
    found
}

fn key_of(callee: &[SyntaxNode], call: &SyntaxNode, origins: &Origins) -> Option<Span> {
    if is_sort_method(callee) {
        return key_lambda(call, None);
    }
    let written: String = callee.iter().flat_map(|part| leaves(part)).map(text).collect();
    // a builtin name that an import rebinds (`from numpy import max`) is not the builtin
    if BUILTINS.contains(&written.as_str()) && origins.is_imported(&written) {
        return None;
    }
    let resolved = origins.resolve(&written);
    let (_, position) = EAGER.iter().find(|(name, _)| *name == resolved)?;
    key_lambda(call, *position)
}

/// Whether the callee ends in `.sort`, the method of a list.
fn is_sort_method(callee: &[SyntaxNode]) -> bool {
    let [.., dot, name] = leaves_of(callee)[..] else {
        return false;
    };
    text(dot) == "." && text(name) == "sort"
}

fn leaves_of(callee: &[SyntaxNode]) -> Vec<&SyntaxNode> {
    callee.iter().flat_map(|part| leaves(part)).collect()
}

/// The lambda given as `key=` or, where the callee takes it there, as the positional argument
/// `position`.
fn key_lambda(call: &SyntaxNode, position: Option<usize>) -> Option<Span> {
    let arguments: Vec<&SyntaxNode> = call
        .children
        .iter()
        .flat_map(|child| {
            if child.kind == "arglist" { child.children.iter().collect() } else { vec![child] }
        })
        .filter(|child| child.kind == "argument")
        .collect();
    let mut positional = 0;
    for argument in arguments {
        let parts = &argument.children;
        if parts.len() == ASSIGNMENT_PARTS && text(&parts[1]) == "=" {
            if text(&parts[0]) == "key" {
                return lambda_of(&parts[2]);
            }
        } else {
            if position == Some(positional) {
                return lambda_of(argument);
            }
            positional += 1;
        }
    }
    None
}

fn lambda_of(node: &SyntaxNode) -> Option<Span> {
    if node.kind == "lambdef" {
        return Some(node.span);
    }
    match node.children.as_slice() {
        [only] => lambda_of(only),
        _ => None,
    }
}
