//! Size and complexity of functions and classes: the NPath complexity of a function and the
//! number of methods of a class.
use super::bodies::own;
use super::helpers::of_kinds;
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const CAP: u64 = 1_000_000_000;

fn product(left: u64, right: u64) -> u64 {
    left.saturating_mul(right).min(CAP)
}

fn blocks_of(node: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    node.children.iter().filter(|c| c.kind == "block")
}

/// The `and` and `or` operators of a condition, each of which adds a path.
fn operators(node: &SyntaxNode) -> u64 {
    u64::from(matches!(node.kind.as_str(), "'and'" | "'or'"))
        + node.children.iter().map(operators).sum::<u64>()
}

fn block_paths(block: &SyntaxNode) -> u64 {
    block
        .children
        .iter()
        .filter(|c| c.kind == "stmt")
        .fold(1, |paths, stmt| product(paths, statement_paths(stmt)))
}

fn statement_paths(stmt: &SyntaxNode) -> u64 {
    stmt.children
        .iter()
        .find(|c| c.kind == "compound_stmt")
        .and_then(|c| c.children.first())
        .map_or(1, compound_paths)
}

fn compound_paths(node: &SyntaxNode) -> u64 {
    match node.kind.as_str() {
        "if_stmt" => if_paths(node),
        "while_stmt" | "for_stmt" => loop_paths(node),
        "try_stmt" => try_paths(node),
        "match_stmt" => match_paths(node),
        "with_stmt" => blocks_of(node).next().map_or(1, block_paths),
        "async_stmt" => node.children.iter().map(compound_paths).max().unwrap_or(1),
        _ => 1,
    }
}

fn if_paths(node: &SyntaxNode) -> u64 {
    let mut arms: Vec<(u64, u64)> = Vec::new();
    let mut otherwise = 1;
    let mut items = node.children.iter();
    while let Some(item) = items.next() {
        match item.kind.as_str() {
            "'if'" | "'elif'" => {
                let condition = items.next().map_or(0, operators);
                let body = items.nth(1).map_or(1, block_paths);
                arms.push((condition, body));
            }
            "'else'" => otherwise = items.nth(1).map_or(1, block_paths),
            _ => {}
        }
    }
    arms.iter()
        .rev()
        .fold(otherwise, |rest, (condition, body)| condition + body + rest)
}

fn loop_paths(node: &SyntaxNode) -> u64 {
    let condition: u64 = node.children.iter().filter(|c| c.kind != "block").map(operators).sum();
    let mut blocks = blocks_of(node);
    let body = blocks.next().map_or(1, block_paths);
    let after = blocks.next().map_or(0, block_paths);
    condition + body + 1 + after
}

fn try_paths(node: &SyntaxNode) -> u64 {
    let mut finally = false;
    let mut total = 0;
    for child in &node.children {
        match child.kind.as_str() {
            "'finally'" => finally = true,
            "block" if !finally => total += block_paths(child),
            _ => {}
        }
    }
    total.max(1)
}

fn match_paths(node: &SyntaxNode) -> u64 {
    let cases: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind == "case_block").collect();
    let wildcard = cases.iter().any(|case| {
        case.children
            .iter()
            .find(|c| c.kind == "patterns")
            .is_some_and(|patterns| text(patterns).trim() == "_")
    });
    let total: u64 = cases.iter().map(|case| blocks_of(case).next().map_or(1, block_paths)).sum();
    if wildcard { total } else { total + 1 }
}

/// A function with more than `max` acyclic paths through its body.
pub fn npath(max: usize) -> FindBoxed {
    let limit = u64::try_from(max).unwrap_or(u64::MAX);
    Box::new(move |root, _| {
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter_map(|visit| {
                let score = blocks_of(visit.node).next().map_or(1, block_paths);
                (score > limit).then(|| Hit::with(visit.node.span, score.to_string()))
            })
            .collect()
    })
}

/// A class that declares more than `max` methods.
pub fn method_count(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["classdef"])
            .into_iter()
            .filter_map(|visit| {
                let count = own(visit.node, &["funcdef"], &["funcdef", "classdef"]).len();
                (count > max).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    })
}
