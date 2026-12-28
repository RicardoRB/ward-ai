//! Raises, empty abstract methods, jumps in `finally`, annotations and boolean ternaries.
use crate::domain::syntax::BINARY_PARTS;
use super::helpers::of_kinds;
use super::shapes::top_level_arguments;
use super::support::{Hit, Pattern, java_pattern};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

fn descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for c in &node.children {
        found.push(c);
        found.extend(descendants(c));
    }
    found
}

fn unwrap_single(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.children.len() == 1 {
        current = &current.children[0];
    }
    current
}

/// A `raise` in an `except` body that names an exception and has no `from`.
#[must_use]
pub fn raise_without_from(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["try_stmt"]) {
        let kids = &visit.node.children;
        for (index, handler) in kids.iter().enumerate() {
            if handler.kind != "except_clause" {
                continue;
            }
            let block = kids[index + 1..]
                .iter()
                .take_while(|c| c.kind != "except_clause")
                .find(|c| c.kind == "block");
            // `raise caught` hands on the exception itself, which a `from` would only chain to itself.
            let caught = handler.children.iter().position(|c| text(c) == "as").and_then(|at| handler.children.get(at + 1)).map(text);
            for node in block.into_iter().flat_map(descendants) {
                let source = text(node);
                let rethrows = caught.as_ref().is_some_and(|name| source == format!("raise{name}"));
                if node.kind == "raise_stmt" && source != "raise" && !source.contains("from") && !rethrows {
                    found.push(Hit::at(node.span));
                }
            }
        }
    }
    found
}

/// Whether `ABC` stands before the first `:` of a class. Only the parts before the body are read:
/// each method of the class asks.
fn names_abc(classdef: &SyntaxNode) -> bool {
    classdef
        .children
        .iter()
        .take_while(|child| child.kind != "block")
        .flat_map(leaves)
        .map(text)
        .take_while(|leaf| leaf != ":")
        .any(|leaf| leaf == "ABC")
}

/// A method of an `ABC` class with an empty body and no decorator.
#[must_use]
pub fn empty_abstract_method(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let decorated = visit.parent().is_some_and(|p| p.kind == "decorated");
            let class = visit.ancestors.iter().rev().find(|a| a.kind == "classdef");
            let abstract_base = class.is_some_and(|c| names_abc(c));
            let tokens: Vec<String> = visit
                .node
                .children
                .iter()
                .filter(|c| c.kind == "block")
                .flat_map(|c| leaves(c))
                .map(text)
                .filter(|t| !t.trim().is_empty())
                .collect();
            !decorated
                && abstract_base
                && !tokens.is_empty()
                && tokens.iter().all(|t| t == "pass" || t == "...")
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

const SCOPES: [&str; 4] = ["funcdef", "classdef", "async_funcdef", "lambdef"];

/// A `return`, `break` or `continue` that leaves a `finally` block.
#[must_use]
pub fn finally_jump(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["try_stmt"]) {
        let kids = &visit.node.children;
        let Some(at) = kids
            .iter()
            .position(|c| text(c) == "finally")
            .filter(|i| i + 1 < kids.len())
        else {
            continue;
        };
        let Some(block) = kids[at + 1..].iter().find(|c| c.kind == "block") else {
            continue;
        };
        for jump in visits(block, &|k| {
            matches!(k, "return_stmt" | "break_stmt" | "continue_stmt")
        }) {
            let loops = jump.node.kind != "return_stmt";
            let enclosed = jump.ancestors.iter().any(|a| {
                SCOPES.contains(&a.kind.as_str())
                    || (loops && matches!(a.kind.as_str(), "for_stmt" | "while_stmt"))
            });
            if !enclosed {
                found.push(Hit::at(jump.node.span));
            }
        }
    }
    found
}

fn balanced(source: &str) -> bool {
    let mut depth = 0_i32;
    for c in source.chars() {
        depth += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

fn invalid_annotation(source: &str) -> bool {
    let first = source.chars().next();
    let last = source.chars().last();
    first.is_none_or(|c| "*/|&^%<>=,.:+-)]}".contains(c))
        || last.is_some_and(|c| "*/|&^%<>=,.:+-([{".contains(c))
        || !balanced(source)
}

fn quoted(node: &SyntaxNode) -> bool {
    let source = text(node);
    let first = source.chars().next();
    leaves(node).len() == 1
        && source.chars().count() >= 2
        && matches!(first, Some('"' | '\''))
        && source.chars().last() == first
}

/// A quoted annotation whose content cannot be an expression.
#[must_use]
pub fn string_annotation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["tfpdef", "annassign", "funcdef"]) {
        let separator = if visit.node.kind == "funcdef" {
            "->"
        } else {
            ":"
        };
        for pair in visit.node.children.windows(2) {
            if text(&pair[0]) == separator && quoted(&pair[1]) {
                let source = text(&pair[1]);
                let inner = source
                    .get(1..source.len() - 1)
                    .map_or(source.as_str(), str::trim);
                if invalid_annotation(inner) {
                    found.push(Hit::at(pair[1].span));
                }
            }
        }
    }
    found
}

static TRUTHY: Pattern = Pattern::new(|| java_pattern("[1-9][0-9]*|True|'[^']+'|\"[^\"]+\""));

fn is_boolean(node: &SyntaxNode, kind: &str) -> bool {
    node.kind == kind && node.children.len() == BINARY_PARTS
}

fn ternary_shaped(value: &SyntaxNode) -> bool {
    if !is_boolean(value, "or_test") || text(&value.children[1]) != "or" {
        return false;
    }
    let and = unwrap_single(&value.children[0]);
    if !is_boolean(and, "and_test") || text(&and.children[1]) != "and" {
        return false;
    }
    let middle = unwrap_single(&and.children[2]);
    let other = unwrap_single(&value.children[2]);
    let boolean = |n: &SyntaxNode| matches!(n.kind.as_str(), "and_test" | "or_test");
    if boolean(middle) || boolean(other) {
        return false;
    }
    let both_comparisons = middle.kind == "comparison" && other.kind == "comparison";
    !both_comparisons && TRUTHY.is_whole_match(&text(middle))
}

/// `cond and a or b` used as an assigned or returned value.
#[must_use]
pub fn and_or_ternary(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt", "return_stmt"])
        .into_iter()
        .filter(|visit| {
            let statement = visit.node;
            let assigned = if statement.kind == "return_stmt" {
                statement.children.len() >= 2
            } else {
                statement.children.iter().any(|c| text(c) == "=")
            };
            assigned
                && statement
                    .children
                    .last()
                    .is_some_and(|last| ternary_shaped(unwrap_single(last)))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// An `__init__` method of a class that yields in its own body.
#[must_use]
pub fn init_generator(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let named = visit
                .node
                .children
                .iter()
                .find(|c| c.kind == "NAME" || c.kind == "name")
                .is_some_and(|n| text(n) == "__init__");
            let in_class = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| a.kind == "classdef" || SCOPES.contains(&a.kind.as_str()))
                .is_some_and(|a| a.kind == "classdef");
            named
                && in_class
                && visits(visit.node, &|k| k == "yield_expr").iter().any(|y| {
                    !y.ancestors
                        .iter()
                        .skip(1)
                        .any(|a| SCOPES.contains(&a.kind.as_str()))
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

static PLAIN_STRING: Pattern = Pattern::new(|| java_pattern("(?s)^[rRbBuU]{0,2}['\"].*"));
static PREFIXED_FSTRING: Pattern = Pattern::new(|| java_pattern("(?s)^[rRbBuU]{0,2}[fF].*"));

fn is_call_trailer(node: &SyntaxNode) -> bool {
    node.kind == "trailer" && text(node).starts_with('(')
}

fn contains_call(node: &SyntaxNode) -> bool {
    (node.kind == "atom_expr" && node.children.iter().any(is_call_trailer))
        || node.children.iter().any(contains_call)
}

fn sole_statement_of_try(ancestors: &[&SyntaxNode]) -> bool {
    for (index, node) in ancestors.iter().enumerate().rev() {
        if node.kind == "block" {
            let only = node.children.iter().filter(|c| c.kind == "stmt").count() == 1;
            return only && index > 0 && ancestors[index - 1].kind == "try_stmt";
        }
    }
    false
}

fn reported_call(expression_child: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let expression = unwrap_single(expression_child);
    let source = text(expression);
    let plain = PLAIN_STRING.is_whole_match(&source) && !PREFIXED_FSTRING.is_whole_match(&source);
    let skipped = matches!(expression.kind.as_str(), "yield_expr" | "namedexpr_test")
        || source.starts_with("await")
        || source.starts_with("yield");
    let bare_call =
        expression.kind == "atom_expr" && expression.children.last().is_some_and(is_call_trailer);
    !(plain || source == "..." || skipped || bare_call)
        && !sole_statement_of_try(ancestors)
        && contains_call(expression)
}

/// An expression statement that contains a call but is not itself a call.
#[must_use]
pub fn unassigned_call_expression(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| v.node.children.len() == 1 && reported_call(&v.node.children[0], &v.ancestors))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A `Thread(...)` call with no `target` and fewer than two positional arguments.
#[must_use]
pub fn thread_instantiation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            let Some(open) = source.find('(').filter(|o| *o > 0) else {
                return false;
            };
            let close = source.rfind(')').filter(|c| *c > open);
            let arguments = close.map_or("", |c| &source[open + 1..c]);
            matches!(&source[..open], "Thread" | "threading.Thread")
                && !arguments.contains("target=")
                && top_level_arguments(arguments)
                    .iter()
                    .filter(|a| !a.contains('='))
                    .count()
                    < 2
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
