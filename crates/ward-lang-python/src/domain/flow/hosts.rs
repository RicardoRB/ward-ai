//! Functions that check the host of a URL and return whether it is acceptable.

use super::super::syntax::{
    THREE_PARTS, children, is_identifier, is_token, leaves, text, tokens as syntax_tokens, words,
};
use super::tokens::{self, Range};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

const HOSTS: [&str; 2] = ["netloc", "hostname"];
const OPERATORS: [&str; 12] = [
    "==", "!=", "in", "is", "<", ">", "<=", ">=", "not", "and", "or", "+",
];
const NESTED: [&str; 4] = ["funcdef", "classdef", "lambdef", "decorated"];
const RETURN_MARK: &str = "<validated-return>";

fn is_host(word: &str) -> bool {
    HOSTS.contains(&word)
}

fn at(all: &[String], index: usize) -> &str {
    all.get(index).map_or("", String::as_str)
}

/// Whether the part compares a host read from the validated value for equality or membership.
fn compares_host(all: &[String], part: Range, made: &HashSet<String>) -> bool {
    let negative = at(all, part.from) == "not";
    let compares =
        tokens::has(all, part, "==") || tokens::has(all, part, "in") && !has_not_in(all, part);
    !negative && compares && reads_host(all, part, made)
}

fn has_not_in(all: &[String], part: Range) -> bool {
    (part.from + 1..part.to).any(|index| all[index] == "in" && all[index - 1] == "not")
}

fn rejection(all: &[String], part: Range, made: &HashSet<String>) -> bool {
    reads_host(all, part, made)
        && (tokens::has(all, part, "!=") || has_not_in(all, part) || is_host_alone(all, part))
}

fn is_host_alone(all: &[String], part: Range) -> bool {
    if (part.from..part.to).any(|index| OPERATORS.contains(&all[index].as_str())) {
        return false;
    }
    part.to > 0 && is_host(at(all, part.to - 1))
}

fn reads_host(all: &[String], part: Range, made: &HashSet<String>) -> bool {
    (part.from + 1..part.to).any(|index| {
        is_host(&all[index]) && all[index - 1] == "." && owned_by(all, part.from, index - 1, made)
    })
}

fn owned_by(all: &[String], from: usize, dot: usize, made: &HashSet<String>) -> bool {
    let mut index = dot as isize - 1;
    while index >= from as isize {
        let token = all[index as usize].as_str();
        if token == ")" || token == "]" {
            index = open_of(all, index as usize, from) as isize - 1;
        } else if token == "." || is_identifier(token) && !OPERATORS.contains(&token) {
            index -= 1;
        } else {
            break;
        }
    }
    tokens::mentions(all, Range::new((index + 1) as usize, dot), made)
}

fn open_of(all: &[String], close: usize, from: usize) -> usize {
    let mut depth = 0;
    for index in (from..=close).rev() {
        let token = all[index].as_str();
        depth += i32::from(token == ")" || token == "]");
        depth -= i32::from(token == "(" || token == "[");
        if depth == 0 {
            return index;
        }
    }
    from
}

/// The assignments `name = value` of a body as the name followed by the tokens of the value.
fn assignments(node: &SyntaxNode) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    collect_assignments(node, &mut found);
    found
}

fn collect_assignments(node: &SyntaxNode, out: &mut Vec<Vec<String>>) {
    if NESTED.contains(&node.kind.as_str()) {
        return;
    }
    let parts = &node.children;
    if node.kind == "expr_stmt" && parts.len() == THREE_PARTS && is_token(&parts[1], "=") {
        let target = words(&parts[0]);
        if target.len() == 1 && is_identifier(&target[0]) {
            let mut row = target;
            row.extend(words(&parts[2]));
            out.push(row);
        }
    }
    for child in parts {
        collect_assignments(child, out);
    }
}

/// The names derived from `parameter` through assignments, the parameter included.
fn made_from(parameter: &str, assigned: &[Vec<String>]) -> HashSet<String> {
    let mut made = HashSet::from([parameter.to_owned()]);
    loop {
        let before = made.len();
        for assignment in assigned {
            let grows = !made.contains(&assignment[0])
                && tokens::mentions(assignment, Range::new(1, assignment.len()), &made);
            if grows {
                made.insert(assignment[0].clone());
            }
        }
        if made.len() <= before {
            return made;
        }
    }
}

fn collect_returns<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    if NESTED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "return_stmt" {
        out.push(node);
        return;
    }
    for child in &node.children {
        collect_returns(child, out);
    }
}

fn site(parameter: &str, how: &str, arguments: Vec<Span>, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: RETURN_MARK.into(),
        qualifier: parameter.into(),
        receiver_type: None,
        annotations: vec!["host".to_owned(), how.to_owned()].into(),
        arguments: arguments.into(),
        span,
    }
}

/// The marks of the returns of a body that validate a host taken from one of its parameters.
#[must_use]
pub fn marks(block: &SyntaxNode, parameters: &[String]) -> Vec<FlowSite> {
    let top = leaves(block);
    let mut returns = Vec::new();
    let mut where_at = Vec::new();
    for (index, statement) in top.iter().enumerate() {
        let before = returns.len();
        collect_returns(statement, &mut returns);
        where_at.extend(std::iter::repeat_n(index, returns.len() - before));
    }
    if returns.is_empty() || parameters.is_empty() {
        return Vec::new();
    }
    let assigned = assignments(block);
    parameters
        .iter()
        .flat_map(|parameter| for_parameter(parameter, &top, &returns, &where_at, &assigned))
        .collect()
}

fn for_parameter(
    parameter: &str,
    top: &[&SyntaxNode],
    returns: &[&SyntaxNode],
    where_at: &[usize],
    assigned: &[Vec<String>],
) -> Vec<FlowSite> {
    let made = made_from(parameter, assigned);
    let guard = top.iter().position(|statement| rejects(statement, &made));
    let mut marks = Vec::new();
    for (index, statement) in returns.iter().enumerate() {
        let guarded = guard.is_some_and(|at| where_at[index] > at);
        match mark(parameter, statement, guarded, &made) {
            Some(found) => marks.push(found),
            None => return Vec::new(),
        }
    }
    marks
}

fn mark(
    parameter: &str,
    statement: &SyntaxNode,
    guarded: bool,
    made: &HashSet<String>,
) -> Option<FlowSite> {
    let nodes = syntax_tokens(statement);
    let all: Vec<String> = nodes.iter().map(|token| text(token).to_owned()).collect();
    let value = Range::new(1, all.len());
    let empty = value.to <= value.from;
    let width = value.to.saturating_sub(value.from);
    let nothing = width == 1 && (all[1] == "False" || all[1] == "None");
    if guarded || empty || nothing {
        return Some(site(parameter, "safe", Vec::new(), statement.span));
    }
    if tokens::has(&all, value, "or") {
        return None;
    }
    let conjuncts = tokens::split(&all, value, "and");
    if conjuncts
        .iter()
        .any(|part| compares_host(&all, *part, made))
    {
        return Some(site(parameter, "safe", Vec::new(), statement.span));
    }
    let mut pairs = Vec::new();
    for part in conjuncts {
        if let Some(call) = tokens::call(&all, part) {
            pairs.extend(derived(&nodes, &all, &call, made));
        }
    }
    (!pairs.is_empty()).then(|| site(parameter, "calls", pairs, statement.span))
}

fn derived(
    nodes: &[&SyntaxNode],
    all: &[String],
    call: &tokens::Call,
    made: &HashSet<String>,
) -> Vec<Span> {
    let mut pairs = Vec::new();
    for argument in &call.arguments {
        if tokens::mentions(all, *argument, made) {
            pairs.push(tokens::span(nodes, call.name));
            pairs.push(tokens::span(nodes, *argument));
        }
    }
    pairs
}

fn rejects(statement: &SyntaxNode, made: &HashSet<String>) -> bool {
    if statement.kind != "if_stmt" {
        return false;
    }
    let conditions = children(statement, "namedexpr_test");
    let blocks = children(statement, "block");
    if conditions.len() != 1 || blocks.len() != 1 {
        return false;
    }
    let body = leaves(blocks[0]);
    let last = body.last().map_or_else(Vec::new, |leaf| words(leaf));
    if last != ["return", "False"] {
        return false;
    }
    let all = words(conditions[0]);
    tokens::split(&all, Range::new(0, all.len()), "or")
        .into_iter()
        .any(|part| rejection(&all, part, made))
}
