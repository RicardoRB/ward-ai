//! Exception handlers by body, and comparison operators.
use crate::domain::syntax::BINARY_PARTS;
use super::exceptions::Scope;
use super::helpers::of_kinds;
use super::shapes::{blocks, has_keyword, statements};
use super::support::{FindBoxed, Hit};
use crate::domain::flow::project::ProjectClasses;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;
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

/// A check of the `except` clauses whose body is wholly matched by `body`; with `sole`, only in a
/// `try` that has one handler, no `else` or `finally` and one statement; with `unless_later`, not
/// when a later handler of the `try` catches every type of the clause, the exception classes of the
/// other modules of the project read through the scopes of the unit when it has them.
pub struct HandlerBodyCheck {
    body: JavaRegex,
    sole: bool,
    unless_later: bool,
    broad: bool,
    message: String,
}

impl HandlerBodyCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(body: JavaRegex, sole: bool, unless_later: bool, message: String) -> Self {
        Self {
            body,
            sole,
            unless_later,
            broad: false,
            message,
        }
    }

    /// Only the handlers that catch everything: a bare `except`, `Exception` or `BaseException`.
    /// A handler of a named error skips an expected failure on purpose.
    #[must_use]
    pub const fn broad(mut self, broad: bool) -> Self {
        self.broad = broad;
        self
    }

    fn find(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        project: ProjectClasses,
    ) -> Vec<RuleMatch> {
        let scope = self
            .unless_later
            .then(|| Scope::of(root, unit, project));
        let mut found = Vec::new();
        for visit in of_kinds(root, &["try_stmt"]) {
            if self.sole && !single(visit.node) {
                continue;
            }
            let kids = &visit.node.children;
            for (index, clause) in kids.iter().enumerate() {
                let matched = kids
                    .get(index + 2)
                    .is_some_and(|b| self.body.is_whole_match(text(b).trim()));
                if catches(clause, self.broad)
                    && matched
                    && !scope
                        .as_ref()
                        .is_some_and(|scope| caught_later(scope, kids, index))
                {
                    found.push(RuleMatch::at(clause.span, self.message.clone()));
                }
            }
        }
        found
    }
}

impl RuleCheck for HandlerBodyCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.find(root, unit, ProjectClasses::new())
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let project = views
            .scopes
            .as_ref()
            .map(ScopeView::project_class_bases)
            .unwrap_or_default();
        self.find(root, unit, project)
    }
}

/// Whether `clause` is an `except` clause the check looks at: a typed one, and a bare one when `broad`.
fn catches(clause: &SyntaxNode, broad: bool) -> bool {
    if !broad {
        return clause.kind == "except_clause";
    }
    if clause.kind != "except_clause" {
        return text(clause) == "except";
    }
    let spelled = spaced_text(clause);
    let mut words = spelled.split_whitespace().skip(1);
    words.next().is_none_or(|class| matches!(class.trim_end_matches(':'), "Exception" | "BaseException"))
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
        && operand.children.len() == BINARY_PARTS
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
        && node.children.len() == BINARY_PARTS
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
