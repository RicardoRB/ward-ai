//! The checks of how statements and declarations sit on lines and in blocks.
use crate::domain::checks::kotlin::source_tokens::{children_of, descendants, first_name, statements, text_of};
use super::{visits_of, with_value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const LISTS: [&str; 2] = ["statements", "classBody"];
const ITEMS: [&str; 2] = ["statement", "classMemberDeclaration"];
const PROPERTY: &str = "propertyDeclaration";
const DECLARATION: &str = "declaration";
/// The statements a variable may be away from its first use, as Checkstyle's default.
const ALLOWED_DISTANCE: usize = 3;
const NESTED: [&str; 3] = ["block", "classBody", "lambdaLiteral"];

fn lists(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| LISTS.contains(&k))
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

/// Each statement or class member that starts on the line where the previous one ends, as
/// Checkstyle's OneStatementPerLine requires.
#[must_use]
pub fn one_statement_per_line(
    root: &SyntaxNode,
    _unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for list in lists(root) {
        let items = list
            .children
            .iter()
            .filter(|c| ITEMS.contains(&c.kind.as_str()));
        let mut previous: Option<&SyntaxNode> = None;
        for item in items {
            if previous.is_some_and(|p| item.span.start_line() == p.span.end_line()) {
                matches.push(RuleMatch::at(item.span, message));
            }
            previous = Some(item);
        }
    }
    matches
}

/// Each property declaration that starts on the line where an earlier declaration of the same
/// statement list or class body starts, as Checkstyle's MultipleVariableDeclarations requires.
#[must_use]
pub fn multiple_declarations(
    root: &SyntaxNode,
    _unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for list in lists(root) {
        let mut previous_line = None;
        for declaration in declarations_of(list) {
            let line = declaration.span.start_line();
            if previous_line == Some(line) {
                matches.push(RuleMatch::at(declaration.span, message));
            }
            previous_line = Some(line);
        }
    }
    matches
}

/// The property declarations of a statement list or class body, in source order.
fn declarations_of(list: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for item in &list.children {
        if item.kind == "statement" {
            for declaration in children_of(item, DECLARATION) {
                found.extend(children_of(declaration, PROPERTY));
            }
        } else if item.kind == "classMemberDeclaration" {
            found.extend(children_of(item, PROPERTY));
        }
    }
    found
}

/// Each `var` whose first use comes more than the allowed number of statements after its
/// declaration in the same block, as Checkstyle's VariableDeclarationUsageDistance does with its
/// defaults; a first use only inside a nested block is not reported.
#[must_use]
pub fn usage_distance(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for visit in visits_of(root, "statements") {
        let statements = statements(visit.node);
        for (index, statement) in statements.iter().enumerate() {
            let Some(variable) = variable_of(statement) else {
                continue;
            };
            let name = text_of(variable);
            if distance_to_use(&statements, index, name) > ALLOWED_DISTANCE {
                matches.push(RuleMatch::at(variable.span, with_value(message, name)));
            }
        }
    }
    matches
}

/// The name leaf of a `var` that the statement declares, if it declares one.
fn variable_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let property = children_of(statement, DECLARATION)
        .into_iter()
        .flat_map(|declaration| children_of(declaration, PROPERTY))
        .next()?;
    if !property.children.iter().any(|c| text_of(c) == "var") {
        return None;
    }
    // A call in the initializer may read from a stream or change state, so the order of the
    // declarations is part of what the code does and the variable cannot move.
    if descendants(property).iter().any(|node| node.kind == "callSuffix") {
        return None;
    }
    children_of(property, "variableDeclaration")
        .first()
        .and_then(|variable| first_name(variable))
}

fn distance_to_use(statements: &[&SyntaxNode], declared: usize, name: &str) -> usize {
    for (index, statement) in statements.iter().enumerate().skip(declared + 1) {
        if uses_outside_nested(statement, name) {
            return index - declared - 1;
        }
        if leaves(statement).iter().any(|leaf| text_of(leaf) == name) {
            return 0;
        }
    }
    0
}

fn uses_outside_nested(node: &SyntaxNode, name: &str) -> bool {
    if NESTED.contains(&node.kind.as_str()) {
        return false;
    }
    if node.children.is_empty() {
        return text_of(node) == name;
    }
    node.children
        .iter()
        .any(|child| uses_outside_nested(child, name))
}
