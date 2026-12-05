//! Exceptions handled in the wrong order and context managers without cleanup.
use super::exceptions::{ancestors, canonical};
use super::helpers::{defined_name, of_kinds};
use super::shapes::top_level_arguments;
use super::support::{Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

// ---- except-subclass-order ----

static IDENTIFIER: Pattern = Pattern::new(|| java_pattern("\\w+"));
static BASE_NAME: Pattern = Pattern::new(|| java_pattern(".*?(\\w+)$"));

fn base_names(class: &SyntaxNode) -> Vec<String> {
    let source = text(class);
    let (open, colon) = (source.find('('), source.find(':'));
    let (Some(open), Some(colon)) = (open, colon) else {
        return Vec::new();
    };
    let Some(close) = source[..colon].rfind(')').filter(|_| colon >= open) else {
        return Vec::new();
    };
    top_level_arguments(&source[open + 1..close])
        .iter()
        .filter_map(|base| BASE_NAME.captures(base).map(|c| c.text(1).to_owned()))
        .collect()
}

fn module_bases(root: &SyntaxNode) -> BTreeMap<String, Vec<String>> {
    let mut bases = BTreeMap::new();
    for visit in of_kinds(root, &["classdef"]) {
        if let Some(name) = defined_name(visit.node) {
            bases.entry(name).or_insert_with(|| base_names(visit.node));
        }
    }
    bases
}

fn handler_type(clause: &SyntaxNode) -> Option<&SyntaxNode> {
    let at = clause.children.iter().position(|c| text(c) == "except")?;
    let next = clause.children.get(at + 1)?;
    let source = text(next);
    (source != "as" && source != ":").then_some(next)
}

fn shadowed_handlers(
    try_statement: &SyntaxNode,
    bases: &BTreeMap<String, Vec<String>>,
) -> Vec<Hit> {
    let mut caught: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for clause in try_statement
        .children
        .iter()
        .filter(|c| c.kind == "except_clause")
    {
        let Some(kind) = handler_type(clause).filter(|k| IDENTIFIER.is_whole_match(&text(k)))
        else {
            continue;
        };
        let name = canonical(&text(kind)).to_owned();
        let above = ancestors(&name, bases);
        if caught.iter().any(|c| above.contains(c)) {
            found.push(Hit::at(kind.span));
        }
        caught.push(name);
    }
    found
}

/// A handler for a class whose ancestor an earlier handler already catches.
#[must_use]
pub fn except_subclass_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let bases = module_bases(root);
    of_kinds(root, &["try_stmt"])
        .iter()
        .flat_map(|visit| shadowed_handlers(visit.node, &bases))
        .collect()
}

// ---- contextmanager-cleanup ----

const HANDLED: &[&str] = &["GeneratorExit", "Exception", "BaseException"];
const SCOPES: &[&str] = &["funcdef", "async_funcdef", "lambdef", "classdef"];

static CONSTANT: Pattern =
    Pattern::new(|| java_pattern("^(None|True|False|\\d[\\w.]*|'[^']*'|\"[^\"]*\")$"));
static CALL_OF: Pattern = Pattern::new(|| java_pattern("^(\\w+)\\(.*"));

fn own_yields(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    of_kinds(function, &["yield_expr"])
        .into_iter()
        .filter(|v| {
            !v.ancestors
                .iter()
                .skip(1)
                .any(|a| SCOPES.contains(&a.kind.as_str()))
        })
        .map(|v| v.node)
        .collect()
}

fn is_context_manager(parent: Option<&SyntaxNode>) -> bool {
    parent.is_some_and(|p| {
        let source = text(p);
        p.kind == "decorated"
            && (source.contains("@contextmanager") || source.contains("@contextlib.contextmanager"))
    })
}

fn last_statement_yields(function: &SyntaxNode) -> bool {
    let Some(block) = function.children.iter().find(|c| c.kind == "block") else {
        return false;
    };
    block
        .children
        .iter()
        .rfind(|c| c.kind == "stmt")
        .is_some_and(|s| text(s).contains("yield"))
}

fn handles_exit(try_statement: &SyntaxNode) -> bool {
    if of_kinds(try_statement, &["yield_expr"]).is_empty() {
        return false;
    }
    try_statement
        .children
        .iter()
        .filter(|c| c.kind == "except_clause")
        .any(|clause| {
            let source = text(clause);
            source == "except:"
                || source == "except"
                || HANDLED
                    .iter()
                    .any(|name| source.starts_with(&format!("except{name}")))
        })
}

fn yields_a_resource(function: &SyntaxNode) -> bool {
    own_yields(function).iter().all(|y| {
        let source = text(y);
        let value = source.strip_prefix("yield").unwrap_or(&source);
        let value = value.strip_prefix("from").unwrap_or(value);
        !(value.is_empty() || CONSTANT.is_whole_match(value))
    })
}

fn cleanup_missing(function: &SyntaxNode) -> bool {
    !own_yields(function).is_empty()
        && yields_a_resource(function)
        && !last_statement_yields(function)
        && !of_kinds(function, &["try_stmt"])
            .iter()
            .any(|v| handles_exit(v.node))
}

fn failing_managers(root: &SyntaxNode) -> BTreeSet<String> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| is_context_manager(v.parent()) && cleanup_missing(v.node))
        .map(|v| defined_name(v.node).unwrap_or_default())
        .collect()
}

fn uses_failing(with: &SyntaxNode, failing: &BTreeSet<String>) -> bool {
    with.children
        .iter()
        .filter(|item| item.kind == "with_item")
        .any(|item| {
            CALL_OF
                .captures(&text(item))
                .is_some_and(|c| failing.contains(c.text(1)))
        })
}

/// A `with` on a generator context manager that never cleans up, inside a generator.
#[must_use]
pub fn contextmanager_cleanup(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let failing = failing_managers(root);
    if failing.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for function in of_kinds(root, &["funcdef"]) {
        if own_yields(function.node).is_empty() {
            continue;
        }
        found.extend(
            visits(function.node, &|k| k == "with_stmt")
                .iter()
                .filter(|w| uses_failing(w.node, &failing))
                .map(|w| Hit::at(w.node.span)),
        );
    }
    found
}
