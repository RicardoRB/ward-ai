//! Exception handlers by body, and comparison operators.
use super::exceptions::Scope;
use super::helpers::of_kinds;
use super::shapes::{blocks, has_keyword, statements};
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{spaced_text, text};
use ward_analysis_engine::domain::regex::JavaRegex;

fn single(attempt: &SyntaxNode) -> bool {
    let clauses = attempt
        .children
        .iter()
        .filter(|c| c.kind == "except_clause")
        .count();
    clauses == 1
        && !has_keyword(attempt, "else")
        && !has_keyword(attempt, "finally")
        && blocks(attempt)
            .first()
            .is_some_and(|b| statements(b).len() == 1)
}

/// An `except` clause whose body is wholly matched by `body`; with `sole`, only in a `try` that
/// has one handler, no `else` or `finally` and one statement; with `unless_later`, not when a later
/// handler of the `try` catches every type of the clause.
pub fn handler_body(body: JavaRegex, sole: bool, unless_later: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut found = Vec::new();
        let scope = unless_later.then(|| Scope::of(root));
        for visit in of_kinds(root, &["try_stmt"]) {
            if sole && !single(visit.node) {
                continue;
            }
            let kids = &visit.node.children;
            for (index, clause) in kids.iter().enumerate() {
                let matched = kids
                    .get(index + 2)
                    .is_some_and(|b| body.is_whole_match(text(b).trim()));
                if clause.kind == "except_clause"
                    && matched
                    && !scope
                        .as_ref()
                        .is_some_and(|scope| caught_later(scope, kids, index))
                {
                    found.push(Hit::at(clause.span));
                }
            }
        }
        found
    })
}

fn caught_later(scope: &Scope, kids: &[SyntaxNode], index: usize) -> bool {
    let later: Vec<String> = kids[index + 1..]
        .iter()
        .filter(|child| child.kind == "except_clause")
        .map(spaced_text)
        .collect();
    scope.caught_by_later(&spaced_text(&kids[index]), &later)
}

fn unwrap_comparison(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.kind != "comparison" && current.children.len() == 1 {
        current = &current.children[0];
    }
    current
}

fn negated_test(node: &SyntaxNode, operator: &str) -> bool {
    if node.kind != "not_test" || node.children.len() != 2 {
        return false;
    }
    let operand = unwrap_comparison(&node.children[1]);
    operand.kind == "comparison"
        && operand.children.len() == 3
        && text(&operand.children[1]) == operator
}

fn literal(source: &str) -> bool {
    let mut chars = source.chars();
    match chars.next() {
        Some('"' | '\'') => true,
        Some(c) if c.is_numeric() => true,
        Some('-') => chars.next().is_some_and(char::is_numeric),
        _ => false,
    }
}

fn is_literal(node: &SyntaxNode) -> bool {
    node.kind == "comparison"
        && node.children.len() == 3
        && matches!(text(&node.children[1]).as_str(), "is" | "isnot")
        && literal(&text(&node.children[2]))
}

/// A comparison written in the way `problem` names, or `None` when the problem is unknown.
pub fn comparison_operator(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    ["not-in", "not-is", "is-literal"]
        .contains(&problem.as_str())
        .then(|| {
            Box::new(move |root: &SyntaxNode, _: &_| {
                of_kinds(root, &["not_test", "comparison"])
                    .into_iter()
                    .filter(|v| match problem.as_str() {
                        "not-in" => negated_test(v.node, "in"),
                        "not-is" => negated_test(v.node, "is"),
                        _ => is_literal(v.node),
                    })
                    .map(|v| Hit::at(v.node.span))
                    .collect()
            }) as FindBoxed
        })
}
