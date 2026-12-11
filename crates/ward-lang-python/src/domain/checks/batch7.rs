//! Unused names, unpacking counts, consecutive statements and metaclass arguments.
use super::helpers::{defined_name, of_kinds};
use super::shapes::{as_if, elements, statements};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

// ---- unused-name ----

static F_STRING: Pattern = Pattern::new(|| java_pattern("^(?i:f|rf|fr)[\"'][\\s\\S]*\\{"));
static WORD: Pattern = Pattern::new(|| java_pattern("[A-Za-z_]\\w*"));
static IGNORED: Pattern = Pattern::new(|| java_pattern("(?:_.*|ignored_.*|unused_.*)"));

fn name_nodes(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    function
        .children
        .iter()
        .filter(|p| p.kind == "parameters")
        .flat_map(|p| p.children.iter().filter(|l| l.kind == "typedargslist"))
        .flat_map(|l| l.children.iter())
        .filter(|part| part.kind == "tfpdef" || part.kind == "vfpdef")
        .map(|part| &part.children[0])
        .collect()
}

fn used_names(function: &SyntaxNode) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    if let Some(body) = function.children.last() {
        for leaf in leaves(body) {
            let word = text(leaf);
            if F_STRING.is_match(&word) {
                // find_all offsets are code points, not bytes.
                let chars: Vec<char> = word.chars().collect();
                used.extend(
                    WORD.find_all(&word)
                        .iter()
                        .map(|(a, b)| chars[*a..*b].iter().collect::<String>()),
                );
            }
            used.insert(word);
        }
    }
    used
}

fn unused_arguments(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        if visit
            .ancestors
            .iter()
            .any(|a| a.kind == "classdef" || a.kind == "decorated")
        {
            continue;
        }
        let used = used_names(visit.node);
        found.extend(
            name_nodes(visit.node)
                .into_iter()
                .filter(|n| {
                    let word = text(n);
                    !used.contains(&word) && !IGNORED.is_whole_match(&word)
                })
                .map(|n| Hit::at(n.span)),
        );
    }
    found
}

fn unused_private_members(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for class in of_kinds(root, &["classdef"]) {
        for method in visits(class.node, &|k| k == "funcdef") {
            let direct = !method
                .ancestors
                .iter()
                .skip(1)
                .any(|a| matches!(a.kind.as_str(), "funcdef" | "classdef" | "decorated"));
            let name = defined_name(method.node).unwrap_or_default();
            if direct && name.starts_with("__") && !name.ends_with("__") {
                let mentions = leaves(class.node)
                    .into_iter()
                    .filter(|l| text(l) == name)
                    .count();
                if mentions <= 1 {
                    found.push(Hit::at(method.node.span));
                }
            }
        }
    }
    found
}

/// An unused argument or private member; `None` when the problem is unknown.
pub fn unused_name(problem: &str) -> Option<FindBoxed> {
    match problem {
        "unused-argument" => Some(Box::new(|root, _| unused_arguments(root))),
        "unused-private-member" => Some(Box::new(|root, _| unused_private_members(root))),
        _ => None,
    }
}

// ---- unpacking-count ----

static DISPLAY: Pattern =
    Pattern::new(|| java_pattern("^[\\(\\[\\{][^\\(\\[\\{\\]\\)\\}]*[\\)\\]\\}]$"));

fn plain_assignment(source: &str) -> Option<(&str, &str)> {
    let split = source.find('=').filter(|s| *s > 0)?;
    let before = source[..split].chars().last()?;
    let bad = source.contains('*') || source[split + 1..].contains('=') || "!<>".contains(before);
    (!bad).then(|| (&source[..split], &source[split + 1..]))
}

fn mismatch(dictionary_wanted: bool, targets: &str, value: &str) -> bool {
    let trimmed = value.trim();
    if dictionary_wanted != trimmed.starts_with('{') || !DISPLAY.is_whole_match(trimmed) {
        return false;
    }
    let (names, items) = (elements(targets), elements(trimmed));
    names.len() >= 2 && !items.is_empty() && names.len() != items.len()
}

/// An unpacking of a tuple or dict display into a different number of names; `None` when the
/// problem is unknown.
pub fn unpacking_count(problem: &str) -> Option<FindBoxed> {
    let dictionary = match problem {
        "dict" => true,
        "tuple" => false,
        _ => return None,
    };
    Some(Box::new(move |root, _| {
        of_kinds(root, &["expr_stmt"])
            .into_iter()
            .filter(|v| {
                let source = text(v.node);
                plain_assignment(source.trim())
                    .is_some_and(|(targets, value)| mismatch(dictionary, targets, value))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    }))
}

// ---- consecutive-statements ----

static ASSIGNMENT: Pattern = Pattern::new(|| java_pattern("^(\\w+)=(?!=)"));

fn tests_name(statement: &SyntaxNode, name: &str) -> bool {
    as_if(statement).is_some_and(|node| {
        let pattern = format!("^if(?:not)?\\Q{name}\\E(?:is(?:not)?None|[=!]=[^:]+)?:");
        super::support::java_pattern(&pattern).is_match(&text(node))
    })
}

fn assignment_then_if(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["block", "file_input"]) {
        let all = statements(visit.node);
        for index in 1..all.len() {
            let assigned = ASSIGNMENT.captures(&text(all[index - 1]));
            if assigned.is_some_and(|a| tests_name(all[index], a.text(1))) {
                found.push(Hit::at(all[index].span));
            }
        }
    }
    found
}

fn confusing_elifs(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["if_stmt"]) {
        let mut previous: Option<&SyntaxNode> = None;
        for child in &visit.node.children {
            if child.kind == "block" {
                previous = Some(child);
            } else if child.fields.get("text").is_some_and(|t| t == "elif")
                && previous
                    .is_some_and(|b| statements(b).last().is_some_and(|s| as_if(s).is_some()))
            {
                found.push(Hit::at(child.span));
            }
        }
    }
    found
}

/// An assignment right before an `if` on the assigned name, or an `elif` after a branch ending in
/// an `if`; `None` when the problem is unknown.
pub fn consecutive_statements(problem: &str) -> Option<FindBoxed> {
    match problem {
        "assignment-expr" => Some(Box::new(|root, _| assignment_then_if(root))),
        "confusing-elif" => Some(Box::new(|root, _| confusing_elifs(root))),
        _ => None,
    }
}

// ---- metaclass-argument ----

static METACLASS_BASE: Pattern =
    Pattern::new(|| java_pattern("^(?:\\w+\\.)*(?:type|ABCMeta|\\w*Meta)$"));
static CLASS_HEADER: Pattern = Pattern::new(|| java_pattern("^class\\w+\\(([^)]*)\\)"));

fn first_parameter(function: &SyntaxNode) -> String {
    let body_start = function
        .children
        .iter()
        .find(|c| c.kind == "block")
        .map_or(usize::MAX, |b| b.span.start_offset());
    of_kinds(function, &["tfpdef"])
        .into_iter()
        .find(|v| v.node.span.start_offset() < body_start)
        .and_then(|v| {
            leaves(v.node)
                .into_iter()
                .map(text)
                .find(|t| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_'))
        })
        .unwrap_or_default()
}

fn function_of(compound: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &compound.children {
        if child.kind == "funcdef" {
            return Some(child);
        }
        if child.kind == "decorated" {
            return child.children.iter().find(|c| c.kind == "funcdef");
        }
    }
    None
}

fn decorator_text(compound: &SyntaxNode) -> String {
    compound
        .children
        .iter()
        .filter(|c| c.kind == "decorated")
        .flat_map(|d| d.children.iter().filter(|c| c.kind == "decorators"))
        .map(text)
        .collect()
}

fn is_metaclass(class: &SyntaxNode) -> bool {
    CLASS_HEADER.captures(&text(class)).is_some_and(|header| {
        header
            .text(1)
            .split(',')
            .any(|b| METACLASS_BASE.is_whole_match(b))
    })
}

fn metaclass_method(compound: &SyntaxNode, class_method_problem: bool) -> Option<Hit> {
    let function = function_of(compound)?;
    let decorators = decorator_text(compound);
    if decorators.contains("@staticmethod") {
        return None;
    }
    let class_method = decorators.contains("@classmethod");
    let first = first_parameter(function);
    let wanted = if class_method { "mcs" } else { "cls" };
    if first.is_empty() || first == wanted {
        return None;
    }
    (class_method_problem == class_method).then(|| Hit::at(function.span))
}

/// A metaclass method whose first parameter is not `cls` (or `mcs` for a class method); `None`
/// when the problem is unknown.
pub fn metaclass_argument(problem: &str) -> Option<FindBoxed> {
    let class_method_problem = match problem {
        "classmethod" => true,
        "method" => false,
        _ => return None,
    };
    Some(Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in of_kinds(root, &["classdef"]) {
            if !is_metaclass(visit.node) {
                continue;
            }
            for block in visit.node.children.iter().filter(|c| c.kind == "block") {
                for statement in block.children.iter().filter(|c| c.kind == "stmt") {
                    for compound in statement
                        .children
                        .iter()
                        .filter(|c| c.kind == "compound_stmt")
                    {
                        found.extend(metaclass_method(compound, class_method_problem));
                    }
                }
            }
        }
        found
    }))
}
