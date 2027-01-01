//! What each `self.<holder>` of a class holds: the one type that all its bindings give it, in any
//! method and in the class body. A binding of a type nobody can name leaves the holder without one,
//! and `None` says nothing. A holder the class never binds, such as an inherited one, has no entry.

use super::names::Typed;
use super::owners::Owners;
use crate::domain::syntax::{children, is_bracketed, is_identifier, is_list, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The holders of one class, each with its type when one is known.
pub(super) type Holders = BTreeMap<String, Typed>;

/// The parts of `item as target`.
const WITH_ITEM_PARTS: usize = 3;

/// The holders of the class `node`, read with `owners` in the scope of that class.
pub(super) fn of(node: &SyntaxNode, owners: &mut Owners<'_>) -> Holders {
    let mut walk = Walk { owners, found: Holders::new() };
    children(node, "block").into_iter().for_each(|block| walk.statements(block, false));
    walk.found
}

struct Walk<'w, 'o> {
    owners: &'w mut Owners<'o>,
    found: Holders,
}

impl Walk<'_, '_> {
    /// `in_method` tells whether a `def` stands between the class and the node: there a holder is
    /// written `self.name`, and in the class body `name`.
    fn statements(&mut self, node: &SyntaxNode, in_method: bool) {
        if node.kind == "classdef" {
            return;
        }
        self.statement(node, in_method);
        let inside = in_method || node.kind == "funcdef";
        let scope = self.owners.enter(node);
        for child in &node.children {
            let narrowed = self.owners.narrow(node, child);
            self.statements(child, inside);
            self.owners.leave(narrowed);
        }
        self.owners.leave(scope);
    }

    fn statement(&mut self, node: &SyntaxNode, in_method: bool) {
        match node.kind.as_str() {
            "expr_stmt" => self.assignment(node, in_method),
            "for_stmt" | "sync_comp_for" => self.targets(node.children.get(1), None, in_method),
            "with_item" if node.children.len() == WITH_ITEM_PARTS => self.targets(node.children.last(), None, in_method),
            _ => {}
        }
    }

    fn assignment(&mut self, node: &SyntaxNode, in_method: bool) {
        let [target, operator, ..] = node.children.as_slice() else { return };
        if operator.kind == "annassign" {
            let typed = self.annotation(operator);
            self.targets(Some(target), typed.as_ref(), in_method);
        } else if operator.kind == "augassign" {
            self.targets(Some(target), None, in_method);
        } else if text(operator) == "=" {
            let Some(value) = node.children.last() else { return };
            if tokens(value).iter().map(|token| text(token)).eq(["None"]) {
                return;
            }
            let typed = self.value(value);
            // A chain `a = b = value` has a target at every other child but the last.
            let targets = node.children[..node.children.len() - 1].iter().step_by(2);
            targets.for_each(|target| self.targets(Some(target), typed.as_ref(), in_method));
        }
    }

    fn annotation(&self, operator: &SyntaxNode) -> Typed {
        operator.children.get(1).and_then(|annotation| self.owners.names().annotated(annotation))
    }

    /// The type of a call, or of a name whose scope gives it one.
    fn value(&self, value: &SyntaxNode) -> Typed {
        if let [name] = tokens(value).as_slice() {
            return self.owners.lookup(text(name)).cloned().flatten();
        }
        self.owners.names().call_of(value)
    }

    /// Binds the holders that `target` stores; the parts of an unpacked target get no type.
    fn targets(&mut self, target: Option<&SyntaxNode>, typed: Option<&String>, in_method: bool) {
        let Some(target) = target else { return };
        if let Some(name) = holder_name(target, in_method) {
            self.bind(name, typed);
        } else if is_list(target) || is_bracketed(target) || target.kind == "star_expr" || target.children.len() == 1 {
            target.children.iter().for_each(|part| self.targets(Some(part), None, in_method));
        }
    }

    fn bind(&mut self, name: String, typed: Option<&String>) {
        let known = self.found.entry(name).or_insert_with(|| typed.cloned());
        if known.as_ref() != typed {
            *known = None;
        }
    }
}

/// The holder that `target` stores, when it is one.
fn holder_name(target: &SyntaxNode, in_method: bool) -> Option<String> {
    let words: Vec<&str> = tokens(target).into_iter().map(text).collect();
    let name = match words.as_slice() {
        ["self" | "cls", ".", name] if in_method => name,
        [name] if !in_method => name,
        _ => return None,
    };
    is_identifier(name).then(|| (*name).to_owned())
}
