//! `super` calls, swaps, string concatenation in loops and unmanaged `open`.
use crate::domain::syntax::ASSIGNMENT_PARTS;
use super::helpers::of_kinds;
use super::shapes::{matching_close, top_level_arguments};
use super::support::{Hit, Pattern, java_pattern};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

/// How many assignments in a row the check reads together.
const CONSECUTIVE_ASSIGNMENTS: usize = 3;

static NAME: Pattern = Pattern::new(|| java_pattern("[A-Za-z_]\\w*"));

fn name_child(node: &SyntaxNode) -> Option<String> {
    node.children
        .iter()
        .find(|c| c.kind == "name" || c.kind == "NAME")
        .map(text)
}

fn super_arguments(source: &str) -> Vec<String> {
    let Some(open) = source.find('(') else {
        return Vec::new();
    };
    let Some(close) = matching_close(source, open) else {
        return Vec::new();
    };
    top_level_arguments(&source[open + 1..close])
        .into_iter()
        .filter(|a| !a.is_empty())
        .collect()
}

fn bases_of(class: &SyntaxNode) -> Vec<String> {
    let source = text(class);
    let (open, colon) = (source.find('('), source.find(':'));
    let (Some(open), Some(colon)) = (open, colon) else {
        return Vec::new();
    };
    if colon < open {
        return Vec::new();
    }
    let Some(close) = source[..colon].rfind(')') else {
        return Vec::new();
    };
    source[open + 1..close]
        .split(',')
        .map(str::to_owned)
        .collect()
}

fn bad_super(arguments: &[String], enclosing: &str, class: &SyntaxNode) -> bool {
    let first = &arguments[0];
    if first.starts_with("type(") {
        return true;
    }
    if first == "self.__class__" {
        return arguments.len() > 1 && arguments[1] == "self";
    }
    NAME.is_whole_match(first) && first != enclosing && !bases_of(class).contains(first)
}

/// A `super(...)` call that names the wrong class; the message's `{value}` is the first
/// argument.
#[must_use]
pub fn bad_super_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter_map(|visit| {
            let source = text(visit.node);
            if !source.starts_with("super(") {
                return None;
            }
            let arguments = super_arguments(&source);
            let class = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| a.kind == "classdef")?;
            let enclosing = name_child(class)?;
            (!arguments.is_empty() && bad_super(&arguments, &enclosing, class))
                .then(|| Hit::with(visit.node.span, arguments[0].clone()))
        })
        .collect()
}

static WORD: Pattern = Pattern::new(|| java_pattern("\\w+"));

fn first_of_kind<'t>(statement: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    visits(statement, &|k| k == kind)
        .into_iter()
        .next()
        .map(|v| v.node)
}

fn simple_assignment(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    first_of_kind(statement, "expr_stmt").filter(|n| {
        let kids = &n.children;
        kids.len() == ASSIGNMENT_PARTS
            && text(&kids[1]) == "="
            && WORD.is_whole_match(&text(&kids[0]))
            && WORD.is_whole_match(&text(&kids[2]))
    })
}

fn swaps(triple: &[&SyntaxNode]) -> bool {
    let side = |at: usize, index: usize| text(&triple[at].children[index]);
    side(0, 0) == side(2, 2) && side(1, 0) == side(0, 2) && side(2, 0) == side(1, 2)
}

/// Three assignments in a row that swap two variables through a temporary.
#[must_use]
pub fn swap_variables(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["block", "file_input"]) {
        let assignments: Vec<Option<&SyntaxNode>> = visit
            .node
            .children
            .iter()
            .map(|c| {
                if c.kind == "stmt" {
                    simple_assignment(c)
                } else {
                    None
                }
            })
            .collect();
        for window in assignments.windows(CONSECUTIVE_ASSIGNMENTS) {
            if let [Some(a), Some(b), Some(c)] = window {
                let triple = [*a, *b, *c];
                if swaps(&triple) {
                    found.push(Hit::at(a.span));
                }
            }
        }
    }
    found
}

static EMPTY_STRING: Pattern = Pattern::new(|| java_pattern("''|\"\""));

fn empty_string_assignment(statement: &SyntaxNode) -> Option<String> {
    let assignment = first_of_kind(statement, "expr_stmt")?;
    let kids = &assignment.children;
    (kids.len() == ASSIGNMENT_PARTS
        && text(&kids[1]) == "="
        && EMPTY_STRING.is_whole_match(&text(&kids[2]))
        && WORD.is_whole_match(&text(&kids[0])))
        .then(|| text(&kids[0]))
}

fn concatenation(statement: &SyntaxNode, result: &str) -> Option<Hit> {
    // str.join cannot consume an async iterator
    if text(statement).trim_start().starts_with("async") {
        return None;
    }
    let lp = first_of_kind(statement, "for_stmt")?;
    let target = text(lp.children.get(1)?);
    let body = lp.children.iter().find(|c| c.kind == "block")?;
    if body.children.iter().filter(|c| c.kind == "stmt").count() != 1 {
        return None;
    }
    let augmented = first_of_kind(body, "expr_stmt")?;
    let kids = &augmented.children;
    (kids.len() == ASSIGNMENT_PARTS
        && text(&kids[1]) == "+="
        && text(&kids[0]) == result
        && text(&kids[2]) == target)
        .then(|| Hit::at(augmented.span))
}

/// `result = ""` followed by a loop that does `result += item`.
#[must_use]
pub fn concat_join(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["block", "file_input"]) {
        let all: Vec<&SyntaxNode> = visit
            .node
            .children
            .iter()
            .filter(|c| c.kind == "stmt")
            .collect();
        for pair in all.windows(2) {
            if let Some(result) = empty_string_assignment(pair[0]) {
                found.extend(concatenation(pair[1], &result));
            }
        }
    }
    found
}

fn managed(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.iter().any(|a| match a.kind.as_str() {
        "with_item" | "with_stmt" | "return_stmt" => true,
        "funcdef" => name_child(a).is_some_and(|n| n == "__enter__"),
        "decorated" => {
            let source = text(a);
            source.contains("@contextmanager") || source.contains("@contextlib.contextmanager")
        }
        _ => false,
    })
}

/// Whether the call is assigned to a name, directly or as a branch of a conditional expression,
/// that a `with` of the same function or module then enters.
fn entered_later(root: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(name) = ancestors.iter().rev().find(|a| a.kind == "expr_stmt").and_then(|statement| {
        let [target, equals, _] = statement.children.as_slice() else { return None };
        (text(equals) == "=").then(|| text(target))
    }) else {
        return false;
    };
    let scope = ancestors.iter().rev().find(|a| a.kind == "funcdef").copied().unwrap_or(root);
    super::bodies::own_scope(scope, &["with_item"]).into_iter().any(|item| {
        item.children.first().is_some_and(|entered| text(entered) == name)
    })
}

/// An `open(...)` call outside `with`, a return or a context-manager method.
#[must_use]
pub fn open_without_with(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| text(v.node).starts_with("open(") && !managed(&v.ancestors) && !entered_later(root, &v.ancestors))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
