//! The NPath complexity of a function: how many acyclic paths run through its body.
use super::trees::{child, children, compact, descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The most paths a function may have.
const MAX: u64 = 200;
const CAP: u64 = 1_000_000_000;

fn product(left: u64, right: u64) -> u64 {
    left.saturating_mul(right).min(CAP)
}

/// The `&&` and `||` operators below `node`, each adding a path to its condition.
fn logical_operators(node: &SyntaxNode) -> u64 {
    let own = u64::from(node.kind == "binary_operator" && matches!(compact(node).as_str(), "&&" | "||"));
    own + node.children.iter().map(logical_operators).sum::<u64>()
}

fn branch(node: &SyntaxNode, kind: &str) -> u64 {
    child(node, kind).map_or(1, paths)
}

fn conditional(node: &SyntaxNode) -> u64 {
    child(node, "condition_list").map_or(0, logical_operators)
}

fn paths(node: &SyntaxNode) -> u64 {
    match node.kind.as_str() {
        "closure_expression" | "function_declaration" | "initializer_declaration" => 1,
        "if_statement" => conditional(node) + branch(node, "code_block") + branch(node, "else_clause"),
        "guard_statement" => conditional(node) + branch(node, "code_block") + 1,
        "while_statement" | "for_in_statement" | "repeat_while_statement" => conditional(node) + branch(node, "code_block") + 1,
        "switch_statement" => switch_cases(node).into_iter().map(paths_of_children).sum::<u64>().max(1),
        "do_statement" => branch(node, "code_block") + child(node, "catch_clauses").map_or(0, catch_paths),
        "conditional_operator" => 2,
        _ => paths_of_children(node),
    }
}

fn paths_of_children(node: &SyntaxNode) -> u64 {
    node.children.iter().fold(1, |total, part| product(total, paths(part)))
}

fn catch_paths(clauses: &SyntaxNode) -> u64 {
    clauses
        .children
        .iter()
        .map(|part| match part.kind.as_str() {
            "catch_clause" => paths_of_children(part),
            "catch_clauses" => catch_paths(part),
            _ => 0,
        })
        .sum()
}

fn switch_cases(switch: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for group in children(switch, "switch_cases") {
        collect_cases(group, &mut found);
    }
    found
}

fn collect_cases<'a>(group: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    found.extend(children(group, "switch_case"));
    for rest in children(group, "switch_cases") {
        collect_cases(rest, found);
    }
}

/// `swift-n-path-complexity`: a function or initializer with more than 200 acyclic paths.
#[must_use]
pub fn n_path_complexity(root: &SyntaxNode) -> Vec<(Span, String)> {
    ["function_declaration", "initializer_declaration"]
        .into_iter()
        .flat_map(|kind| descendants(root, kind))
        .map(|function| (function, paths_of_children(function)))
        .filter(|(_, count)| *count > MAX)
        .map(|(function, count)| (function.span, count.to_string()))
        .collect()
}
