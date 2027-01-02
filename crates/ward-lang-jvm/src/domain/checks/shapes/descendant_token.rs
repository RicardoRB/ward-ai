//! Syntax nodes of the kinds a project lists that hold too few or too many nodes of other listed
//! kinds beneath them.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// What is counted beneath which nodes, and how many are allowed.
pub struct Limits {
    /// The kinds of the nodes to look beneath.
    pub parents: Vec<String>,
    /// The kinds of the nodes to count.
    pub limited: Vec<String>,
    /// The nearest level counted: 1 is a child.
    pub minimum_depth: usize,
    /// The deepest level counted.
    pub maximum_depth: usize,
    /// The fewest nodes allowed.
    pub minimum_number: usize,
    /// The most nodes allowed.
    pub maximum_number: usize,
    /// Add the counts of every limited kind and check the sum.
    pub sum: bool,
}

fn tally(node: &SyntaxNode, depth: usize, limits: &Limits, counts: &mut BTreeMap<String, usize>) {
    for child in &node.children {
        let level = depth + 1;
        if level >= limits.minimum_depth && level <= limits.maximum_depth && limits.limited.iter().any(|kind| child.kind == *kind) {
            *counts.entry(child.kind.to_string()).or_default() += 1;
        }
        if level < limits.maximum_depth {
            tally(child, level, limits, counts);
        }
    }
}

fn check(node: &SyntaxNode, limits: &Limits, hits: &mut Vec<Hit>) {
    let mut counts: BTreeMap<String, usize> = limits.limited.iter().map(|k| (k.clone(), 0)).collect();
    tally(node, 0, limits, &mut counts);
    let totals: Vec<(String, usize)> =
        if limits.sum { vec![(limits.limited.join(", "), counts.values().sum())] } else { counts.into_iter().collect() };
    for (kind, count) in totals {
        let problem = if count < limits.minimum_number {
            format!("{} has {count} of {kind} beneath it, fewer than {}", node.kind, limits.minimum_number)
        } else if count > limits.maximum_number {
            format!("{} has {count} of {kind} beneath it, more than {}", node.kind, limits.maximum_number)
        } else {
            continue;
        };
        hits.push(Hit::with(node.span, problem));
    }
}

fn walk(node: &SyntaxNode, limits: &Limits, hits: &mut Vec<Hit>) {
    if limits.parents.iter().any(|kind| node.kind == *kind) {
        check(node, limits, hits);
    }
    for child in &node.children {
        walk(child, limits, hits);
    }
}

/// The nodes of a parent kind whose count of limited kinds is outside the allowed range.
pub fn descendant_token(limits: Limits) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        if !limits.parents.is_empty() && !limits.limited.is_empty() {
            walk(root, &limits, &mut hits);
        }
        hits
    })
}
