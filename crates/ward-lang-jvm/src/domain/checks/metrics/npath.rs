//! The NPath complexity of a method: how many acyclic paths run through its body.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const CAP: u64 = 1_000_000_000;

fn product(left: u64, right: u64) -> u64 {
    left.saturating_mul(right).min(CAP)
}

fn of_kind<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn block_paths(block: &SyntaxNode) -> u64 {
    of_kind(block, "blockStatement")
        .into_iter()
        .fold(1, |paths, child| product(paths, block_statement(child)))
}

fn block_statement(node: &SyntaxNode) -> u64 {
    node.children
        .iter()
        .find(|c| c.kind == "statement")
        .map_or(1, statement)
}

fn logical(node: &SyntaxNode) -> u64 {
    u64::from(matches!(node.kind.as_str(), "'&&'" | "'||'"))
        + node.children.iter().map(logical).sum::<u64>()
}

fn logical_operators(node: &SyntaxNode) -> u64 {
    node.children
        .iter()
        .filter(|c| c.kind != "statement")
        .map(logical)
        .sum()
}

fn if_paths(node: &SyntaxNode) -> u64 {
    let branches = of_kind(node, "statement");
    let first = branches.first().map_or(1, |b| statement(b));
    let otherwise = branches.get(1).map_or(1, |b| statement(b));
    logical_operators(node) + first + otherwise
}

fn loop_paths(node: &SyntaxNode) -> u64 {
    let body = of_kind(node, "statement")
        .first()
        .map_or(1, |b| statement(b));
    logical_operators(node) + body + 1
}

fn group_paths(group: &SyntaxNode) -> u64 {
    of_kind(group, "blockStatement")
        .into_iter()
        .fold(1, |paths, child| product(paths, block_statement(child)))
}

fn switch_paths(node: &SyntaxNode) -> u64 {
    let groups = of_kind(node, "switchBlockStatementGroup");
    let total: u64 = groups.iter().map(|g| group_paths(g)).sum();
    let has_default = groups.iter().any(|g| {
        g.children
            .iter()
            .any(|label| label.children.iter().any(|p| p.kind == "'default'"))
    });
    if has_default { total } else { total + 1 }
}

fn try_paths(node: &SyntaxNode) -> u64 {
    let body = of_kind(node, "block").first().map_or(1, |b| block_paths(b));
    let catches: u64 = of_kind(node, "catchClause")
        .into_iter()
        .map(|clause| {
            of_kind(clause, "block")
                .first()
                .map_or(1, |b| block_paths(b))
        })
        .sum();
    body + catches
}

fn statement(node: &SyntaxNode) -> u64 {
    let has = |kind: &str| node.children.iter().any(|c| c.kind == kind);
    if has("'if'") {
        if_paths(node)
    } else if ["'while'", "'for'", "'do'"].iter().any(|k| has(k)) {
        loop_paths(node)
    } else if has("'switch'") {
        switch_paths(node)
    } else if has("'try'") {
        try_paths(node)
    } else {
        of_kind(node, "block").first().map_or(1, |b| block_paths(b))
    }
}

fn body(scope: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &scope.children {
        if child.kind == "methodBody" {
            return child.children.iter().find(|part| part.kind == "block");
        }
        if child.kind == "block" {
            return Some(child);
        }
    }
    None
}

/// A method or constructor with more than `max` paths.
pub fn npath(max: u64) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| {
            k == "methodDeclaration" || k == "constructorDeclaration"
        })
        .into_iter()
        .filter_map(|visit| {
            let score = body(visit.node).map_or(1, block_paths);
            (score > max)
                .then(|| Hit::with_limit(visit.node.span, score.to_string(), max.to_string()))
        })
        .collect()
    })
}
