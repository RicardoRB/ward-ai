//! The `flag-parameter-only-selects-branch` check: a boolean parameter that the body only reads as
//! the test of an `if` or a conditional expression, and that a caller of the same file passes as
//! a literal `True` or `False`.
//!
//! Such a parameter makes one name stand for two functions; the call `fetch(config, True)` does
//! not say which one runs. The check reads one file, so a function must be defined once in it and
//! be called in it; a function with a decorator other than `staticmethod` or `classmethod` is
//! skipped because the decorator may change how it is called.

use crate::domain::syntax::{ASSIGNMENT_PARTS, CONDITIONAL_EXPRESSION_PARTS};
use super::helpers::{defined_name, of_kinds};
use super::support::Hit;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

/// A parameter that can hold a flag.
struct Parameter<'t> {
    name: String,
    node: &'t SyntaxNode,
    /// The index among the positional parameters; none for a keyword-only one.
    position: Option<usize>,
}

/// A call of a name with the literal booleans it passes.
struct Call {
    attribute: bool,
    /// Whether each positional argument is a boolean literal.
    positional: Vec<bool>,
    keywords: Vec<String>,
}

/// The flag parameters that only choose a branch and are passed as a literal.
#[must_use]
pub fn flag_parameter_only_selects_branch(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let definitions = of_kinds(root, &["funcdef"]);
    let calls = literal_calls(root);
    definitions
        .iter()
        .flat_map(|definition| flagged(definition, &definitions, &calls))
        .collect()
}

fn flagged(definition: &Visit, all: &[Visit], calls: &HashMap<String, Vec<Call>>) -> Vec<Hit> {
    let Some(name) = defined_name(definition.node) else {
        return Vec::new();
    };
    let defined_once = all.iter().filter(|other| defined_name(other.node).as_deref() == Some(&name)).count() == 1;
    let Some(binding) = Binding::of(definition) else {
        return Vec::new();
    };
    let Some(callers) = calls.get(&name).filter(|_| defined_once && !name.starts_with("__")) else {
        return Vec::new();
    };
    parameters(definition.node)
        .into_iter()
        .filter(|parameter| parameter.position.is_none_or(|position| position >= binding.shift))
        .filter(|parameter| passed_as_literal(parameter, callers, &binding))
        .filter(|parameter| only_tested(definition.node, &parameter.name))
        .map(|parameter| Hit::with(parameter.node.span, parameter.name))
        .collect()
}

/// How a call reaches the function: through an attribute for a method, binding `self` or `cls`.
struct Binding {
    in_class: bool,
    /// How many leading parameters a call binds itself.
    shift: usize,
}

impl Binding {
    /// The binding of a function; none when a decorator may change its calls.
    fn of(definition: &Visit) -> Option<Self> {
        let in_class = definition
            .ancestors
            .iter()
            .rev()
            .find(|ancestor| matches!(ancestor.kind.as_str(), "funcdef" | "classdef"))
            .is_some_and(|ancestor| ancestor.kind == "classdef");
        let shift = match decorators(definition).as_slice() {
            [] => usize::from(in_class),
            [only] if only == "staticmethod" => 0,
            [only] if only == "classmethod" => usize::from(in_class),
            _ => return None,
        };
        Some(Self { in_class, shift })
    }
}

fn decorators(definition: &Visit) -> Vec<String> {
    let Some(decorated) = definition.parent().filter(|parent| parent.kind == "decorated") else {
        return Vec::new();
    };
    of_kinds(decorated, &["decorator"])
        .into_iter()
        .filter(|decorator| decorator.ancestors.len() <= 2)
        .map(|decorator| text(decorator.node).trim_start_matches('@').trim().to_owned())
        .collect()
}

fn parameters(definition: &SyntaxNode) -> Vec<Parameter<'_>> {
    let Some(list) = definition.children.iter().find(|part| part.kind == "parameters") else {
        return Vec::new();
    };
    let mut parts: Vec<&SyntaxNode> = Vec::new();
    for part in &list.children {
        if part.kind == "typedargslist" {
            parts.extend(part.children.iter());
        } else {
            parts.push(part);
        }
    }
    let mut found = Vec::new();
    let mut position = Some(0_usize);
    let mut skip_next = false;
    for (at, part) in parts.iter().enumerate() {
        match part.kind.as_str() {
            "'*'" | "'**'" | "*" | "**" => {
                position = None;
                skip_next = true;
            }
            "','" | "," => skip_next = false,
            "tfpdef" if skip_next => skip_next = false,
            "tfpdef" => {
                if let Some(parameter) = flag_candidate(part, parts.get(at + 1..), position) {
                    found.push(parameter);
                }
                position = position.map(|index| index + 1);
            }
            _ => {}
        }
    }
    found
}

/// A parameter without an annotation other than `bool` and with no default other than a boolean.
fn flag_candidate<'t>(parameter: &'t SyntaxNode, after: Option<&[&SyntaxNode]>, position: Option<usize>) -> Option<Parameter<'t>> {
    let name = text(parameter.children.first()?);
    let annotation_ok = parameter.children.get(2).is_none_or(|annotation| text(annotation) == "bool");
    let default_ok = match after {
        Some([equals, default, ..]) if text(equals) == "=" => matches!(text(default).as_str(), "True" | "False"),
        _ => true,
    };
    (annotation_ok && default_ok).then_some(Parameter { name, node: parameter, position })
}

/// Whether a caller passes the parameter as a literal boolean.
fn passed_as_literal(parameter: &Parameter, callers: &[Call], binding: &Binding) -> bool {
    callers.iter().filter(|call| call.attribute == binding.in_class).any(|call| {
        let keyword = call.keywords.contains(&parameter.name);
        let positional = parameter
            .position
            .and_then(|position| position.checked_sub(binding.shift))
            .is_some_and(|index| call.positional.get(index).copied().unwrap_or(false));
        keyword || positional
    })
}

// ---- the uses of the parameter ----

/// Whether every use of `name` in the body is the whole test of an `if` or a conditional.
fn only_tested(definition: &SyntaxNode, name: &str) -> bool {
    let Some(block) = definition.children.iter().find(|part| part.kind == "block") else {
        return false;
    };
    let uses: Vec<Visit> = of_kinds(block, &["NAME"])
        .into_iter()
        .filter(|visit| text(visit.node) == name && is_read(visit))
        .collect();
    !uses.is_empty() && uses.iter().all(is_whole_test)
}

/// Whether a name token reads a variable: not an attribute name and not a keyword of a call.
fn is_read(visit: &Visit) -> bool {
    let mut chain = visit.ancestors.iter().rev();
    let (Some(_), Some(holder)) = (chain.next(), chain.next()) else {
        return true;
    };
    let attribute = holder.kind == "trailer" && holder.children.first().is_some_and(|part| text(part) == ".");
    !(attribute || is_keyword_label(visit))
}

/// Whether the name is the keyword of a call argument (`g(flag=1)`): the first of the three parts
/// of an `argument`, reached through the single-child nodes above the name.
fn is_keyword_label(visit: &Visit) -> bool {
    let mut child = visit.node;
    for parent in visit.ancestors.iter().rev() {
        if parent.children.len() == 1 {
            child = parent;
            continue;
        }
        return parent.kind == "argument" && parent.children.len() == ASSIGNMENT_PARTS && std::ptr::eq(&parent.children[0], child);
    }
    false
}

/// Whether the use is a whole `if`/`elif` test or the condition of a conditional expression,
/// possibly under `not`.
fn is_whole_test(visit: &Visit) -> bool {
    let mut child = visit.node;
    for parent in visit.ancestors.iter().rev() {
        let parts = parent.children.as_slice();
        let negation = parent.kind == "not_test" && parts.len() == 2;
        if parts.len() == 1 || negation {
            child = parent;
            continue;
        }
        let Some(at) = parts.iter().position(|part| std::ptr::eq(part, child)) else {
            return false;
        };
        return is_test_position(parent, at);
    }
    false
}

fn is_test_position(parent: &SyntaxNode, at: usize) -> bool {
    let parts = parent.children.as_slice();
    match parent.kind.as_str() {
        "if_stmt" => at > 0 && matches!(text(&parts[at - 1]).as_str(), "if" | "elif"),
        "test" => parts.len() == CONDITIONAL_EXPRESSION_PARTS && at == 2 && text(&parts[1]) == "if",
        _ => false,
    }
}

// ---- the calls ----

fn literal_calls(root: &SyntaxNode) -> HashMap<String, Vec<Call>> {
    let mut found: HashMap<String, Vec<Call>> = HashMap::new();
    for visit in of_kinds(root, &["atom_expr"]) {
        if let Some((name, call)) = read_call(visit.node) {
            found.entry(name).or_default().push(call);
        }
    }
    found
}

fn read_call(node: &SyntaxNode) -> Option<(String, Call)> {
    let parts = node.children.as_slice();
    let (last, before) = parts.split_last()?;
    let arguments = call_arguments(last)?;
    let (name, attribute) = match before {
        [atom] if atom.kind == "atom" && atom.children.len() == 1 && atom.children[0].kind == "name" => (text(atom), false),
        [.., trailer] if trailer.kind == "trailer" && trailer.children.first().is_some_and(|part| text(part) == ".") => {
            (text(trailer.children.get(1)?), true)
        }
        _ => return None,
    };
    let mut call = Call { attribute, positional: Vec::new(), keywords: Vec::new() };
    for argument in arguments {
        match argument.children.as_slice() {
            [value] => call.positional.push(is_boolean_literal(value)),
            [label, equals, value] if text(equals) == "=" => {
                if is_boolean_literal(value) {
                    call.keywords.push(text(label));
                }
            }
            _ => break,
        }
    }
    Some((name, call))
}

fn call_arguments(trailer: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let parts = trailer.children.as_slice();
    if trailer.kind != "trailer" || parts.first().is_none_or(|part| text(part) != "(") {
        return None;
    }
    let inside: Vec<&SyntaxNode> = parts.iter().filter(|part| matches!(part.kind.as_str(), "arglist" | "argument")).collect();
    Some(match inside.as_slice() {
        [list] if list.kind == "arglist" => list.children.iter().filter(|part| part.kind == "argument").collect(),
        other => other.to_vec(),
    })
}

fn is_boolean_literal(value: &SyntaxNode) -> bool {
    matches!(text(value).as_str(), "True" | "False")
}
