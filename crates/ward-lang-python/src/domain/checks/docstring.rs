//! Docstrings that are missing, empty, unfinished or silent about a parameter.
use crate::domain::syntax::TRIPLE_QUOTE_LEN;
use super::class_index::{Info, classes, enclosing_class};
use super::helpers::{of_kinds, token_leaves};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text};

static ENTRY_NAME: Pattern = Pattern::new(|| java_pattern("^\\*{0,2}(\\w+)"));

fn first_leaf(node: &SyntaxNode) -> Option<&SyntaxNode> {
    token_leaves(node).find(|leaf| !leaf_text(leaf).trim().is_empty() && leaf.kind != "EOF")
}

pub(super) fn docstring(scope: &SyntaxNode) -> Option<&SyntaxNode> {
    let block = scope.children.iter().find(|c| c.kind == "block")?;
    first_leaf(block).filter(|leaf| leaf.kind == "STRING")
}

pub(super) fn docstrings(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found: Vec<&SyntaxNode> = first_leaf(root)
        .filter(|l| l.kind == "STRING")
        .into_iter()
        .collect();
    found.extend(
        of_kinds(root, &["classdef", "funcdef"])
            .into_iter()
            .filter_map(|visit| docstring(visit.node)),
    );
    found
}

pub(super) fn body(leaf: &SyntaxNode) -> String {
    let token = text(leaf);
    let stripped = token.trim_start_matches(|c| "rRuUbB".contains(c));
    let chars: Vec<char> = stripped.chars().collect();
    let triple = stripped.starts_with("\"\"\"") || stripped.starts_with("'''");
    let quote = if triple { TRIPLE_QUOTE_LEN } else { 1 };
    if chars.len() < 2 * quote {
        return String::new();
    }
    chars[quote..chars.len() - quote].iter().collect()
}

fn missing_period(leaf: &SyntaxNode) -> bool {
    let source = body(leaf);
    let summary = source.trim().split('\n').next().unwrap_or_default().trim();
    !source.trim().is_empty() && !summary.ends_with('.')
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

fn documented(source: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut names = BTreeSet::new();
    let Some(header) = lines.iter().position(|l| l.trim() == "Args:") else {
        return names;
    };
    let header_indent = indent(lines[header]);
    let mut entry_indent: Option<usize> = None;
    for line in &lines[header + 1..] {
        if line.trim().is_empty() {
            continue;
        }
        let here = indent(line);
        if here <= header_indent {
            break;
        }
        let expected = *entry_indent.get_or_insert(here);
        if let Some(entry) = ENTRY_NAME
            .captures(&line.trim().replace("\\_", "_"))
            .filter(|_| here == expected)
        {
            names.insert(entry.text(1).to_owned());
        }
    }
    names
}

fn parameters(function: &SyntaxNode) -> Vec<String> {
    let body_start = function
        .children
        .iter()
        .find(|c| c.kind == "block")
        .map_or(usize::MAX, |c| c.span.start_offset());
    of_kinds(function, &["tfpdef"])
        .into_iter()
        .filter(|v| v.node.span.start_offset() < body_start)
        .filter_map(|v| {
            leaves(v.node)
                .into_iter()
                .map(text)
                .find(|t| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_'))
        })
        .collect()
}

/// Whether the docstring has a section of its own for keyword arguments.
fn lists_keywords(source: &str) -> bool {
    source.split('\n').any(|line| matches!(line.trim(), "Keyword Args:" | "Keyword Arguments:"))
}

/// The name of the `**` parameter.
fn keywords_parameter(function: &SyntaxNode) -> Option<String> {
    let tokens = leaves(function);
    let star = tokens.iter().position(|token| text(token) == "**")?;
    tokens.get(star + 1).map(|name| text(name))
}

fn is_private(scope: &SyntaxNode) -> bool {
    leaves(scope)
        .get(1)
        .is_some_and(|name| text(name).starts_with('_'))
}

pub(super) fn nested_in_function(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.iter().any(|a| a.kind == "funcdef")
}

fn inherits_member(
    info: &Info<'_>,
    member: &str,
    known: &BTreeMap<String, Info<'_>>,
    seen: &mut BTreeSet<String>,
) -> bool {
    info.bases.iter().any(|base| {
        let simple = base.split('[').next().unwrap_or(base);
        let simple = simple.rsplit('.').next().unwrap_or(simple).trim();
        known.get(simple).is_some_and(|parent| {
            seen.insert(simple.to_owned())
                && (parent.members.contains(member) || inherits_member(parent, member, known, seen))
        })
    })
}

fn overrides(
    function: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    known: &BTreeMap<String, Info<'_>>,
) -> bool {
    let name = leaves(function).get(1).map(|l| text(l)).unwrap_or_default();
    known
        .get(&enclosing_class(ancestors))
        .is_some_and(|info| inherits_member(info, &name, known, &mut BTreeSet::new()))
}

fn missing_in(root: &SyntaxNode, kind: &str) -> Vec<Hit> {
    of_kinds(root, &[kind])
        .into_iter()
        .filter(|v| !is_private(v.node) && docstring(v.node).is_none())
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn missing_functions(root: &SyntaxNode) -> Vec<Hit> {
    let known = classes(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            !is_private(v.node)
                && docstring(v.node).is_none()
                && !nested_in_function(&v.ancestors)
                && !overrides(v.node, &v.ancestors, &known)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn undocumented_params(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let Some(doc) = docstring(visit.node) else {
            continue;
        };
        let source = body(doc);
        if !source.contains("Args:") {
            continue;
        }
        let mut names = documented(&source);
        if lists_keywords(&source) {
            names.extend(keywords_parameter(visit.node));
        }
        found.extend(
            parameters(visit.node)
                .iter()
                .filter(|p| !names.contains(*p) && !matches!(p.as_str(), "self" | "cls"))
                .map(|_| Hit::at(doc.span)),
        );
    }
    found
}

/// A docstring problem of the kind `problem` names, or `None` when the problem is unknown.
pub fn docstring_check(problem: &str) -> Option<FindBoxed> {
    if let Some(found) = super::docstring_form::form_check(problem) {
        return Some(found);
    }
    if let Some(found) = super::docstring_sections::section_check(problem) {
        return Some(found);
    }
    let problem = problem.to_owned();
    [
        "missing-module",
        "missing-class",
        "missing-function",
        "empty",
        "trailing-period",
        "undocumented-param",
    ]
    .contains(&problem.as_str())
    .then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| match problem.as_str() {
            "missing-module" => first_leaf(root)
                .filter(|leaf| leaf.kind != "STRING")
                .map(|leaf| Hit::at(leaf.span))
                .into_iter()
                .collect(),
            "missing-class" => missing_in(root, "classdef"),
            "missing-function" => missing_functions(root),
            "empty" => docstrings(root)
                .into_iter()
                .filter(|l| body(l).trim().is_empty())
                .map(|l| Hit::at(l.span))
                .collect(),
            "trailing-period" => docstrings(root)
                .into_iter()
                .filter(|l| missing_period(l))
                .map(|l| Hit::at(l.span))
                .collect(),
            _ => undocumented_params(root),
        }) as FindBoxed
    })
}
