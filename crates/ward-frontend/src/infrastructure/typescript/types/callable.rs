//! Conditional, function and constructor types.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;
use std::collections::VecDeque;
use super::T;

impl B<'_, '_> {
    pub(super) fn conditional_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "extends" | "?" | ":" => children.push(self.lit(c)),
                _ if field(n, "left") == Some(c) => children.push(self.uoip(c)),
                _ if field(n, "right") == Some(c) => match c.kind() {
                    "function_type" => children.push(self.function_type(c)),
                    "constructor_type" => children.push(self.constructor_type(c)),
                    _ => children.push(self.uoip(c)),
                },
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "conditionalType", children)
    }

    /// `functionType`: `typeParameters? '(' parameterList? ')' '=>' type_`.
    pub(super) fn function_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=>" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                "type_predicate" => children.push(self.predicate_type(c)),
                "asserts" => {
                    let mut items = VecDeque::new();
                    let atom = self.asserts(c, &mut items);
                    items.push_front(T::Atom(atom));
                    children.push(r(self.src, "type_", vec![self.climb_union(&mut items, 0)]));
                }
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "functionType", children)
    }

    pub(super) fn constructor_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" | "=>" | "abstract" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "constructorType", children)
    }
}
