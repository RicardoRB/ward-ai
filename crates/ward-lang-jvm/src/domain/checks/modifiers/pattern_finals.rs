//! Pattern variables not declared `final`.
use crate::domain::checks::node_readers::{has};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves, text, visits};

const EXPRESSION: &str = "expression";

const ASSIGNMENTS: [&str; 12] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
    "'>>>='",
];

fn binds_variable(tokens: &[&str]) -> bool {
    let is_name = |t: &str| t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$');
    match tokens {
        [.., before, last] => is_name(last) && (is_name(before) || *before == ">" || *before == "]"),
        _ => false,
    }
}

/// The name a type pattern or the typed target of an `instanceof` binds, when it is not final.
fn unfinal_pattern_name(target: &SyntaxNode) -> Option<String> {
    let tokens: Vec<&str> = leaves(target).into_iter().map(leaf_text).collect();
    match target.kind.as_str() {
        "pattern" => (!tokens.contains(&"(") && !kids(target, "variableModifier").iter().any(|m| text(m) == "final"))
            .then(|| kid(target, "variableDeclarators").map(text))
            .flatten(),
        "typeType" => binds_variable(&tokens).then(|| tokens[tokens.len() - 1].to_owned()),
        _ => None,
    }
}

/// Whether `name` is assigned, incremented or decremented anywhere in `scope`.
fn assigned_in(scope: &SyntaxNode, name: &str) -> bool {
    all_descendants(scope).into_iter().filter(|n| n.kind == EXPRESSION).any(|n| match n.children.as_slice() {
        [target, op, _] => text(target) == name && ASSIGNMENTS.contains(&op.kind.as_str()),
        [first, second] => {
            let step = |n: &SyntaxNode| matches!(n.kind.as_str(), "'++'" | "'--'");
            (step(second) && text(first) == name) || (step(first) && text(second) == name)
        }
        _ => false,
    })
}

/// A `case Type name:` label that binds a variable which is not `final` and never assigned in the
/// group of statements the label leads to.
fn unfinal_colon_label(visit: &Visit<'_>, root: &SyntaxNode) -> Option<Hit> {
    let label = visit.node;
    let name = kid(label, "identifier").filter(|_| has(label, "typeType")).map(text)?;
    if kids(label, "variableModifier").iter().any(|m| text(m) == "final") {
        return None;
    }
    let scope = visit.ancestors.iter().rev().find(|a| a.kind == "switchBlockStatementGroup").copied().unwrap_or(root);
    (!assigned_in(scope, &name)).then(|| Hit::at(label.span))
}

/// A type pattern, after `instanceof` or in a `case`, whose variable is not declared `final` and is
/// never assigned in the block that holds it.
pub fn unfinal_pattern_variable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == EXPRESSION || k == "pattern" || k == "switchLabel") {
            let node = visit.node;
            if node.kind == "switchLabel" {
                hits.extend(unfinal_colon_label(&visit, root));
                continue;
            }
            let (target, reported) = if node.kind == EXPRESSION {
                match node.children.last().filter(|_| has(node, "'instanceof'")) {
                    Some(target) => (target, node),
                    None => continue,
                }
            } else if visit.parent().is_some_and(|p| p.kind == EXPRESSION && has(p, "'instanceof'")) {
                continue;
            } else {
                (node, node)
            };
            let Some(name) = unfinal_pattern_name(target) else {
                continue;
            };
            let scope_kinds = ["block", "switchLabeledRule", "switchBlockStatementGroup"];
            let scope = visit.ancestors.iter().rev().find(|a| scope_kinds.contains(&a.kind.as_str())).copied().unwrap_or(root);
            if !assigned_in(scope, &name) {
                hits.push(Hit::at(reported.span));
            }
        }
        hits
    })
}
