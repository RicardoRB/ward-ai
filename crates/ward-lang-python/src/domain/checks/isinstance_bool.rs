//! `isinstance(value, int)` guards that let `True` and `False` through, because `bool` is an `int`.
//!
//! Only a negated check whose branch leaves the function is read: `if not isinstance(v, (int,
//! float)): raise ...` or `... return`. A branch that does anything else, a check that is not
//! negated, and a name the function also tests against `bool` or with `type()` are left alone.
use super::batch14::{parse_call, resolve};
use super::helpers::{is_token, module_definitions, of_kinds, unwrap_any};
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

/// A negated `isinstance(name, int)` or `isinstance(name, (int, float))` that stops the function
/// and lets `True` and `False` through.
#[must_use]
pub fn isinstance_number_accepts_bool(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let names = Names {
        aliases: import_aliases(root, Some(unit.path())),
        defined: module_definitions(root).into_keys().collect(),
    };
    let mut hits = Vec::new();
    for visit in of_kinds(root, &["if_stmt"]) {
        for (condition, block) in guards(visit.node) {
            if !leaves_the_function(block) {
                continue;
            }
            for operand in operands(condition) {
                let Some(subject) = negated(operand).and_then(|checked| names.number_check(checked)) else { continue };
                if !excludes_bool(scope_of(&visit, root), &subject) {
                    hits.push(Hit::at(operand.span));
                }
            }
        }
    }
    hits
}
