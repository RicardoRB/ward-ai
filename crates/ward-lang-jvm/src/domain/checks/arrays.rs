//! The `array-range` check: a literal index, offset or length outside a local array.
use super::jnodes::kid;
use super::jsyntax::{assignment_target, assignments};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const EXPRESSION: &str = "expression";
const INITIALIZER: &str = "variableInitializer";
const INDEXED_PARTS: usize = 4;
const TRANSFER_ARGUMENTS: usize = 3;
const MAX_DIGITS: usize = 9;

/// What `array-range` looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `a[i]` with a literal index outside the array.
    Index,
    /// `write(a, off, len)` or `read(a, off, len)` with an offset outside the array.
    Offset,
    /// The same call with a length that does not fit.
    Length,
}

impl Mode {
    /// The mode named in a rule body.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "index" => Some(Self::Index),
            "offset" => Some(Self::Offset),
            "length" => Some(Self::Length),
            _ => None,
        }
    }
}

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

fn declared_length(declarator: &SyntaxNode, new_array: &JavaRegex) -> Option<i64> {
    let init = kid(declarator, INITIALIZER)?;
    if let Some(created) = new_array.whole_captures(&text(init)) {
        return created.text(1).parse().ok();
    }
    let array = kid(init, "arrayInitializer")?;
    i64::try_from(
        array
            .children
            .iter()
            .filter(|c| c.kind == INITIALIZER)
            .count(),
    )
    .ok()
}

fn lengths(body: &SyntaxNode, new_array: &JavaRegex) -> BTreeMap<String, i64> {
    let reassigned: BTreeSet<String> = assignments(body)
        .into_iter()
        .map(assignment_target)
        .collect();
    all_descendants(body)
        .into_iter()
        .filter(|node| node.kind == "variableDeclarator")
        .filter_map(|declarator| {
            let length = declared_length(declarator, new_array)?;
            let name = all_descendants(declarator)
                .into_iter()
                .find(|n| n.kind == "variableDeclaratorId")
                .map(text)
                .unwrap_or_default();
            (!reassigned.contains(&name)).then_some((name, length))
        })
        .collect()
}

fn literal(node: &SyntaxNode, whole: &JavaRegex) -> Option<i64> {
    let written = text(node);
    (whole.is_whole_match(&written) && written.len() < MAX_DIGITS).then(|| written.parse().ok())?
}

fn bad_index(node: &SyntaxNode, lengths: &BTreeMap<String, i64>, number: &JavaRegex) -> bool {
    let parts = &node.children;
    if node.kind != EXPRESSION || parts.len() != INDEXED_PARTS || text(&parts[1]) != "[" {
        return false;
    }
    let length = lengths.get(&text(&parts[0]));
    let index = literal(&parts[2], number);
    matches!((length, index), (Some(l), Some(i)) if i < 0 || i >= *l)
}

fn bad_transfer(
    node: &SyntaxNode,
    mode: Mode,
    lengths: &BTreeMap<String, i64>,
    number: &JavaRegex,
) -> bool {
    let transfer = node.kind == "methodCall"
        && node
            .children
            .iter()
            .any(|c| c.kind == "identifier" && matches!(text(c).as_str(), "write" | "read"));
    if !transfer {
        return false;
    }
    let arguments = call_arguments_of_list(node);
    if arguments.len() != TRANSFER_ARGUMENTS {
        return false;
    }
    let (Some(&length), Some(offset), Some(count)) = (
        lengths.get(&text(arguments[0])),
        literal(arguments[1], number),
        literal(arguments[2], number),
    ) else {
        return false;
    };
    let offset_bad = offset < 0 || offset > length;
    if mode == Mode::Offset {
        offset_bad
    } else {
        !offset_bad && (count < 0 || offset + count > length)
    }
}

fn call_arguments_of_list(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(call)
        .into_iter()
        .find(|n| n.kind == "expressionList")
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

/// A literal index, offset or length outside a local array of known length.
pub fn array_range(mode: Mode) -> FindBoxed {
    let new_array = pattern("^new[\\w.<>]+\\[(\\d+)\\]$");
    let number = pattern("^-?\\d+$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            matches!(k, "methodDeclaration" | "constructorDeclaration")
        }) {
            let known = lengths(visit.node, &new_array);
            if known.is_empty() {
                continue;
            }
            for node in all_descendants(visit.node) {
                let bad = if mode == Mode::Index {
                    bad_index(node, &known, &number)
                } else {
                    bad_transfer(node, mode, &known, &number)
                };
                if bad {
                    hits.push(Hit::at(node.span));
                }
            }
        }
        hits
    })
}
