//! `isinstance(value, int)` guards that let `True` and `False` through, because `bool` is an `int`.
//!
//! A guard rejects values: a negated check whose branch leaves the function, an `assert`, or a
//! positive check whose refusal is a `raise` or `return None`. A `while` condition, a comprehension
//! filter and an `all` or `any` over the checks select values too. A check that only picks a branch,
//! and a name the function also tests against `bool` or with `type()`, are left alone.
use super::batch14::{parse_call, resolve};
use super::helpers::{is_token, module_definitions, of_kinds, unwrap_any};
use super::returns::statement_leaves;
use super::statements::{body, words};
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::is_identifier;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

/// The offset of the block from its `if` or `elif`: the keyword, the test, the colon, the block.
const BLOCK_AFTER_KEYWORD: usize = 3;
const NUMBERS: [&str; 3] = ["int", "float", "complex"];

struct Names {
    aliases: Aliases,
    defined: BTreeSet<String>,
}

impl Names {
    fn builtin(&self, word: &str) -> bool {
        resolve(&[word.to_owned()], &self.aliases, &self.defined).as_deref() == Some(word)
    }

    /// The words of a type argument that is `int` or a tuple of `int`, `float` and `complex`.
    fn numeric_types(&self, argument: &[String]) -> bool {
        let inside = match argument {
            [open, inner @ .., close] if open == "(" && close == ")" => inner,
            other => other,
        };
        let types: Vec<&String> = inside.iter().filter(|w| *w != ",").collect();
        types.iter().any(|w| *w == "int")
            && types.iter().all(|w| NUMBERS.contains(&w.as_str()) && self.builtin(w))
            && inside.iter().filter(|w| *w == ",").count() < types.len()
    }

    /// The name a check `isinstance(name, number types)` tests, when the operand is one.
    fn number_check(&self, operand: &SyntaxNode) -> Option<Vec<String>> {
        let call = parse_call(operand)?;
        let [function] = call.path.as_slice() else { return None };
        if function != "isinstance" || call.awaited || !call.after.is_empty() || !self.builtin(function) {
            return None;
        }
        let [subject, types] = call.arguments.as_slice() else { return None };
        let dotted = subject.iter().enumerate().all(|(at, w)| if at % 2 == 0 { is_identifier(w) } else { w == "." });
        (dotted && subject.len() % 2 == 1 && self.numeric_types(types)).then(|| subject.clone())
    }
}

/// The operand under a `not`, when the operand is negated.
fn negated(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    let operand = unwrap_any(operand);
    (operand.kind == "not_test" && operand.children.len() == 2 && is_token(&operand.children[0], "not"))
        .then(|| unwrap_any(&operand.children[1]))
}

fn operands(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    let condition = unwrap_any(condition);
    if condition.kind == "or_test" {
        condition.children.iter().filter(|c| !is_token(c, "or")).collect()
    } else {
        vec![condition]
    }
}

/// Whether the branch ends by raising or returning, but not by `return NotImplemented`, which
/// hands a binary operator to the other operand.
fn leaves_the_function(block: &SyntaxNode) -> bool {
    let Some(last) = body(block).last().copied() else { return false };
    let spelled = words(last);
    spelled.first().is_some_and(|w| w == "raise" || w == "return") && spelled != ["return", "NotImplemented"]
}

/// Whether the scope tests `subject` against `bool`, or reads its exact type.
fn excludes_bool(scope: &SyntaxNode, subject: &[String]) -> bool {
    of_kinds(scope, &["atom_expr"]).into_iter().any(|visit| {
        let Some(call) = parse_call(visit.node) else { return false };
        match call.path.as_slice() {
            [function] if function == "type" => call.arguments.first().is_some_and(|a| a == subject),
            [function] if function == "isinstance" => {
                call.arguments.first().is_some_and(|a| a == subject)
                    && call.arguments.get(1).is_some_and(|a| a.iter().any(|w| w == "bool"))
            }
            _ => false,
        }
    })
}

fn scope_of<'t>(visit: &Visit<'t>, root: &'t SyntaxNode) -> &'t SyntaxNode {
    visit.ancestors.iter().rev().find(|a| a.kind == "funcdef").copied().unwrap_or(root)
}

fn guards(statement: &SyntaxNode) -> impl Iterator<Item = (&SyntaxNode, &SyntaxNode)> {
    let parts = &statement.children;
    (0..parts.len()).filter(|&at| is_token(&parts[at], "if") || is_token(&parts[at], "elif")).filter_map(move |at| {
        let block = parts.get(at + BLOCK_AFTER_KEYWORD).filter(|b| b.kind == "block")?;
        Some((parts.get(at + 1)?, block))
    })
}

/// The operands of an `or` or `and` condition that test `isinstance(name, number types)`.
fn positive_checks<'t>(condition: &'t SyntaxNode, names: &Names) -> Vec<(&'t SyntaxNode, Vec<String>)> {
    let condition = unwrap_any(condition);
    let parts = match condition.kind.as_str() {
        "or_test" | "and_test" => condition.children.iter().filter(|c| !is_token(c, "or") && !is_token(c, "and")).collect(),
        _ => vec![condition],
    };
    parts.into_iter().filter_map(|part| Some((part, names.number_check(part)?))).collect()
}

/// Whether the statement turns the value down: `raise`, `return` or `return None`.
fn refusal(statement: &SyntaxNode) -> bool {
    let spelled = words(statement);
    spelled.first().is_some_and(|w| w == "raise") || spelled == ["return"] || spelled == ["return", "None"]
}

fn refuses(block: &SyntaxNode) -> bool {
    body(block).last().is_some_and(|last| refusal(last))
}

/// The refusal right after `statement` in the block that holds it.
fn followed_by_refusal(visit: &Visit<'_>) -> bool {
    let Some(parent) = visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input") else {
        return false;
    };
    let siblings = statement_leaves(parent);
    let next = siblings.iter().position(|s| std::ptr::eq(*s, visit.node)).and_then(|at| siblings.get(at + 1));
    next.is_some_and(|next| refusal(next))
}

/// The conditions of an `if` that lets only some values through: its `else` refuses, or every
/// branch leaves and a refusal follows. A branch that itself refuses rejects the numbers instead.
fn accepting_conditions<'t>(visit: &Visit<'t>) -> Vec<&'t SyntaxNode> {
    let branches: Vec<(&SyntaxNode, &SyntaxNode)> = guards(visit.node).collect();
    let blocks = visit.node.children.iter().filter(|c| c.kind == "block").count();
    let otherwise = (blocks > branches.len()).then(|| visit.node.children.iter().rev().find(|c| c.kind == "block")).flatten();
    let rejects = match otherwise {
        Some(block) => refuses(block),
        None => branches.iter().all(|(_, block)| leaves_the_function(block)) && followed_by_refusal(visit),
    };
    branches.into_iter().filter(|(_, block)| rejects && !refuses(block)).map(|(condition, _)| condition).collect()
}

/// Every check inside `condition`, under `and`, `or` and `not`.
fn all_checks<'t>(condition: &'t SyntaxNode, names: &Names) -> Vec<(&'t SyntaxNode, Vec<String>)> {
    let condition = unwrap_any(condition);
    if let Some(inner) = negated(condition) {
        return all_checks(inner, names);
    }
    if matches!(condition.kind.as_str(), "or_test" | "and_test") {
        let parts = condition.children.iter().filter(|c| !is_token(c, "or") && !is_token(c, "and"));
        return parts.flat_map(|part| all_checks(part, names)).collect();
    }
    names.number_check(condition).map(|subject| (condition, subject)).into_iter().collect()
}

/// The element of the comprehension that the call `all(...)` or `any(...)` reads.
fn quantified<'t>(call: &'t SyntaxNode, names: &Names) -> Option<&'t SyntaxNode> {
    let [function, trailer] = call.children.as_slice() else { return None };
    let quantifier = ["all", "any"].iter().any(|word| is_token(unwrap_any(function), word) && names.builtin(word));
    let mut inside = unwrap_any(trailer.children.get(1).filter(|_| quantifier)?);
    if inside.kind == "atom" {
        inside = unwrap_any(inside.children.get(1)?);
    }
    match inside.children.as_slice() {
        [element, generator] if generator.kind.ends_with("comp_for") => Some(element),
        _ => None,
    }
}

/// The `isinstance` checks of `statement` that stop, refuse or filter out everything but numbers.
fn rejections<'t>(visit: &Visit<'t>, names: &Names) -> Vec<(&'t SyntaxNode, Vec<String>)> {
    let second = visit.node.children.get(1);
    match visit.node.kind.as_str() {
        "assert_stmt" => second.map(|test| positive_checks(test, names)).unwrap_or_default(),
        "while_stmt" | "comp_if" => second.map(|test| all_checks(test, names)).unwrap_or_default(),
        "atom_expr" => quantified(visit.node, names).map(|test| all_checks(test, names)).unwrap_or_default(),
        _ => branch_rejections(visit, names),
    }
}

fn branch_rejections<'t>(visit: &Visit<'t>, names: &Names) -> Vec<(&'t SyntaxNode, Vec<String>)> {
    let mut found: Vec<_> = guards(visit.node)
        .filter(|(_, block)| leaves_the_function(block))
        .flat_map(|(condition, _)| operands(condition))
        .filter_map(|operand| Some((operand, names.number_check(negated(operand)?)?)))
        .collect();
    found.extend(accepting_conditions(visit).into_iter().flat_map(|condition| positive_checks(condition, names)));
    found
}

/// An `isinstance(name, int)` or `isinstance(name, (int, float))` that guards a function, so that
/// `True` and `False` get through: negated before leaving, asserted, positive before a refusal, or
/// selecting what a loop or comprehension keeps.
#[must_use]
pub fn isinstance_number_accepts_bool(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let names = Names {
        aliases: import_aliases(root, Some(unit.path())),
        defined: module_definitions(root).into_keys().collect(),
    };
    let mut hits = Vec::new();
    for visit in of_kinds(root, &["if_stmt", "assert_stmt", "while_stmt", "comp_if", "atom_expr"]) {
        for (operand, subject) in rejections(&visit, &names) {
            if !excludes_bool(scope_of(&visit, root), &subject) {
                hits.push(Hit::at(operand.span));
            }
        }
    }
    hits
}
