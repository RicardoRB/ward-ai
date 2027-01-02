//! `collection-initializer-preferred`: a local variable that holds a new `List`, `HashSet`,
//! `SortedSet`, `Dictionary`, `SortedDictionary` or `SortedList` with no initializer, and the
//! statements right after it that only call `Add` on the variable. A collection initializer adds
//! the same elements. An argument that mentions the variable stays out of an initializer, so such
//! a call ends the run, and the type must be known.

use super::library::{FACT_KINDS, as_call, core, type_of};
use crate::domain::modern::{single_variable, statement};
use crate::domain::syntax::{child, text, tokens};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("collection-initializer-preferred", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;

/// The collections whose `Add` an initializer calls, with the number of arguments of that `Add`.
const COLLECTIONS: [(&str, usize); 6] = [
    ("System.Collections.Generic.List", 1),
    ("System.Collections.Generic.HashSet", 1),
    ("System.Collections.Generic.SortedSet", 1),
    ("System.Collections.Generic.Dictionary", 2),
    ("System.Collections.Generic.SortedDictionary", 2),
    ("System.Collections.Generic.SortedList", 2),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    lists(root, types, &mut found);
    found
}

fn lists(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "statement_list" {
        let statements: Vec<&SyntaxNode> = node.children.iter().map(statement).collect();
        for (at, first) in statements.iter().enumerate() {
            if let Some((name, creation, adds)) = declared(first, types)
                && statements.get(at + 1).is_some_and(|next| add_call(next, &name, adds))
            {
                found.push(creation.span);
            }
        }
    }
    node.children.iter().for_each(|c| lists(c, types, found));
}

/// The variable, the creation and the arguments of its `Add` for `T x = new T(...);` of a known collection.
fn declared<'a>(statement: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<(String, &'a SyntaxNode, usize)> {
    if statement.kind != "declaration_statement" {
        return None;
    }
    let (name, declarator) = single_variable(statement)?;
    let creation = core(child(declarator, "local_variable_initializer")?.children.first()?);
    let plain = creation.kind == "object_creation_expression" && creation.children.last().is_some_and(|c| text(c) == ")");
    let ty = type_of(types, creation).filter(|t| plain && t.array_depth == 0)?;
    let (_, adds) = COLLECTIONS.iter().find(|(collection, _)| *collection == ty.name)?;
    Some((name, creation, *adds))
}

/// Whether `statement` is `name.Add(...)` with `adds` plain arguments that do not mention `name`.
fn add_call(statement: &SyntaxNode, name: &str, adds: usize) -> bool {
    let Some(expression) = child(statement, "statement_expression") else { return false };
    let Some(call) = as_call(core(expression)) else { return false };
    call.name == "Add" && text(call.receiver) == name && call.args.len() == adds && call.args.iter().all(|a| !tokens(a).iter().any(|t| t == name))
}
