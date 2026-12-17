//! The NPath complexity of a function: how many acyclic paths run through its body.
//!
//! shortcut: only the operators of a condition add paths; one inside a plain statement does not.

use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const CAP: u64 = 1_000_000_000;
const OPERATORS: [&str; 4] = ["'&&'", "'||'", "'??'", "'?'"];
/// The nodes that stand for a function in the report, nearest first.
const FUNCTIONS: [&str; 4] = ["functionDeclaration", "propertyMemberDeclaration", "methodDefinition", "anonymousFunction"];

fn product(left: u64, right: u64) -> u64 {
    left.saturating_mul(right).min(CAP)
}

fn parts<'t>(node: &'t SyntaxNode, kind: &'t str) -> impl Iterator<Item = &'t SyntaxNode> {
    node.children.iter().filter(move |part| part.kind == kind)
}

fn operators(node: &SyntaxNode) -> u64 {
    u64::from(OPERATORS.contains(&node.kind.as_str())) + node.children.iter().map(operators).sum::<u64>()
}

/// The operators of the parts of a statement that are not statements themselves.
fn condition(node: &SyntaxNode) -> u64 {
    node.children.iter().filter(|part| part.kind != "statement").map(operators).sum()
}

fn list_paths(list: &SyntaxNode) -> u64 {
    parts(list, "statement").fold(1, |paths, statement| product(paths, statement_paths(statement)))
}

fn statement_paths(statement: &SyntaxNode) -> u64 {
    let Some(inner) = statement.children.first() else { return 1 };
    match inner.kind.as_str() {
        "block" => parts(inner, "statementList").next().map_or(1, list_paths),
        "ifStatement" => if_paths(inner),
        "iterationStatement" => condition(inner) + parts(inner, "statement").next().map_or(1, statement_paths) + 1,
        "tryStatement" => try_paths(inner),
        "switchStatement" => switch_paths(inner),
        _ => 1,
    }
}

fn if_paths(node: &SyntaxNode) -> u64 {
    let mut branches = parts(node, "statement");
    let then = branches.next().map_or(1, statement_paths);
    let otherwise = branches.next().map_or(1, statement_paths);
    condition(node) + then + otherwise
}

fn block_paths(block: Option<&SyntaxNode>) -> u64 {
    block.and_then(|b| parts(b, "statementList").next()).map_or(1, list_paths)
}

fn try_paths(node: &SyntaxNode) -> u64 {
    let body = block_paths(parts(node, "block").next());
    let handlers: u64 = parts(node, "catchProduction").map(|clause| block_paths(parts(clause, "block").next())).sum();
    body + handlers
}

fn switch_paths(node: &SyntaxNode) -> u64 {
    let clauses: Vec<&SyntaxNode> = parts(node, "caseBlock")
        .flat_map(|block| block.children.iter())
        .flat_map(|group| group.children.iter().chain(std::iter::once(group)))
        .filter(|clause| matches!(clause.kind.as_str(), "caseClause" | "defaultClause"))
        .collect();
    let total: u64 = clauses.iter().map(|clause| parts(clause, "statementList").next().map_or(1, list_paths)).sum();
    if clauses.iter().any(|clause| clause.kind == "defaultClause") { total } else { total + 1 }
}

fn body_paths(body: &SyntaxNode) -> u64 {
    parts(body, "sourceElements")
        .flat_map(|elements| parts(elements, "sourceElement"))
        .flat_map(|element| parts(element, "statement"))
        .fold(1, |paths, statement| product(paths, statement_paths(statement)))
}

/// Reports a function with more paths than `max`.
#[derive(Debug, Clone)]
pub struct NPathCheck {
    max: u64,
    message: String,
}

impl NPathCheck {
    /// The check; `{value}` and `{max}` of the message are the paths and the limit.
    #[must_use]
    pub fn new(max: usize, message: String) -> Self {
        Self { max: u64::try_from(max).unwrap_or(u64::MAX), message }
    }
}

impl RuleCheck for NPathCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "functionBody")
            .into_iter()
            .filter_map(|visit| {
                let score = body_paths(visit.node);
                let place = visit.ancestors.iter().rev().find(|a| FUNCTIONS.contains(&a.kind.as_str())).map_or(visit.node, |a| a);
                (score > self.max).then(|| {
                    let message = self.message.replace("{value}", &score.to_string()).replace("{max}", &self.max.to_string());
                    RuleMatch::at(place.span, message)
                })
            })
            .collect()
    }
}
