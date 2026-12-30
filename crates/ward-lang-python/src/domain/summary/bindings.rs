//! The names that the statements of a scope bind, or that the header of a compound statement
//! narrows, each with its type when one is known.

use super::names::{Names, Typed, is_dotted};
use crate::domain::syntax::{children, identifier, is_identifier, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The parts of `target operator`, the fewest an assignment has.
const ASSIGNED: usize = 2;
const EXCEPT_PARTS: usize = 4;
const WITH_ITEM_PARTS: usize = 3;
/// The parts of `name := value`.
const WALRUS_PARTS: usize = 3;

/// Reads bindings, resolving the types they name through the imports of the module.
pub(super) struct Bindings<'n, 'o> {
    pub(super) names: &'n Names<'o>,
}

impl Bindings<'_, '_> {
    /// The target of `target = value` or `target: Type`, with the type it gets. A constant `None`
    /// says nothing about the type, so it gives no entry.
    pub(super) fn assignment(&self, node: &SyntaxNode) -> Option<(String, Typed)> {
        if node.kind != "expr_stmt" || node.children.len() < ASSIGNED {
            return None;
        }
        let target: Vec<&str> = tokens(&node.children[0]).into_iter().map(text).collect();
        if !is_dotted(&target) {
            return None;
        }
        let operator = &node.children[1];
        let typed = if operator.kind == "annassign" {
            operator.children.get(1).and_then(|annotation| self.names.annotated(annotation))
        } else if text(operator) == "=" {
            let value = node.children.last()?;
            if tokens(value).iter().map(|t| text(t)).eq(["None"]) {
                return None;
            }
            self.names.call_of(value)
        } else {
            return None;
        };
        Some((target.concat(), typed))
    }

    /// The names a scope binds in its own statements, each with the one type all of them give it.
    pub(super) fn of_scope(&self, scope: &SyntaxNode) -> Vec<(String, Typed)> {
        let mut found = BTreeMap::new();
        scope.children.iter().for_each(|child| self.collect(child, &mut found));
        found.into_iter().collect()
    }

    fn collect(&self, node: &SyntaxNode, found: &mut BTreeMap<String, Typed>) {
        match node.kind.as_str() {
            "funcdef" | "classdef" | "lambdef" | "sync_comp_for" => return,
            "expr_stmt" => {
                if let Some((name, typed)) = self.assignment(node).filter(|(name, _)| !name.contains('.')) {
                    bind(found, name, typed);
                }
            }
            "with_item" if node.children.len() == WITH_ITEM_PARTS => {
                let name = tokens(&node.children[2]);
                if let [name] = name.as_slice() {
                    bind(found, text(name).to_owned(), self.names.call_of(&node.children[0]));
                }
            }
            "namedexpr_test" if node.children.len() == WALRUS_PARTS && text(&node.children[1]) == ":=" => {
                bind(found, identifier(&node.children[0]), None);
            }
            "for_stmt" => {
                let names = node.children.get(1).map(tokens).unwrap_or_default();
                names.into_iter().map(text).filter(|word| is_identifier(word)).for_each(|word| bind(found, word.to_owned(), None));
            }
            _ => {}
        }
        node.children.iter().for_each(|child| self.collect(child, found));
    }

    pub(super) fn parameters(&self, function: &SyntaxNode) -> Vec<(String, Typed)> {
        let mut found = Vec::new();
        let mut pending: Vec<&SyntaxNode> = children(function, "parameters");
        while let Some(node) = pending.pop() {
            if node.kind == "tfpdef" {
                let typed = node.children.get(2).and_then(|annotation| self.names.annotated(annotation));
                if let Some(name) = node.children.first() {
                    found.push((identifier(name), typed));
                }
                continue;
            }
            pending.extend(&node.children);
        }
        found
    }

    /// `isinstance(name, Type)`, alone or joined with `and`.
    pub(super) fn by_test(&self, test: &SyntaxNode, found: &mut Vec<(String, Typed)>) {
        if test.kind == "and_test" {
            test.children.iter().for_each(|part| self.by_test(part, found));
            return;
        }
        let words: Vec<&str> = tokens(test).into_iter().map(text).collect();
        let ["isinstance", "(", name, ",", types @ .., ")"] = words.as_slice() else {
            // the grammar wraps every condition; look inside a single wrapper
            if let [inner] = test.children.as_slice() {
                self.by_test(inner, found);
            }
            return;
        };
        if is_identifier(name) {
            // A tuple of types names no single owner.
            let typed = is_dotted(types).then(|| self.names.resolve(&types.concat()));
            found.push(((*name).to_owned(), typed));
        }
    }

    /// `except Type as name`.
    pub(super) fn by_except(&self, clause: &SyntaxNode, found: &mut Vec<(String, Typed)>) {
        if clause.kind != "except_clause" || clause.children.len() != EXCEPT_PARTS {
            return;
        }
        let types: Vec<&str> = tokens(&clause.children[1]).into_iter().map(text).collect();
        let name: Vec<&str> = tokens(&clause.children[3]).into_iter().map(text).collect();
        if let [name] = name.as_slice() {
            let typed = is_dotted(&types).then(|| self.names.resolve(&types.concat()));
            found.push(((*name).to_owned(), typed));
        }
    }
}

fn bind(found: &mut BTreeMap<String, Typed>, name: String, typed: Typed) {
    let known = found.entry(name).or_insert_with(|| typed.clone());
    if *known != typed {
        *known = None;
    }
}
