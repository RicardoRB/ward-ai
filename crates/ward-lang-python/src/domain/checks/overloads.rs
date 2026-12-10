//! `@overload` definitions that are not next to each other.
use super::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

fn children_of<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn is_overload(decorated: &SyntaxNode) -> bool {
    children_of(decorated, "decorators")
        .iter()
        .any(|d| matches!(text(d).trim(), "@overload" | "@typing.overload"))
}

fn overload_of(statement: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let function = children_of(statement, "compound_stmt")
        .into_iter()
        .flat_map(|compound| children_of(compound, "decorated"))
        .filter(|decorated| is_overload(decorated))
        .flat_map(|decorated| children_of(decorated, "funcdef"))
        .next()?;
    let name = leaves(function).get(1).map(|l| text(l)).unwrap_or_default();
    Some((name, function))
}

fn sequence(statements: &[&SyntaxNode], found: &mut Vec<Hit>) {
    let mut seen = BTreeSet::new();
    let mut previous = String::new();
    for statement in statements {
        if let Some((name, function)) = overload_of(statement) {
            if seen.contains(&name) && name != previous {
                found.push(Hit::at(function.span));
            }
            seen.insert(name.clone());
            previous = name;
        } else {
            previous.clear();
        }
    }
}

/// An overload of a name that another definition separates from the earlier overloads.
#[must_use]
pub fn overload_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in visits(root, &|_| true) {
        let statements = children_of(visit.node, "stmt");
        if statements.len() >= 2 {
            sequence(&statements, &mut found);
        }
    }
    found
}
