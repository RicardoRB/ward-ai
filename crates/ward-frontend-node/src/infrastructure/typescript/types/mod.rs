//! TypeScript types: `type_`, the union and intersection levels and `primaryType`. Unions and the
//! postfix `[]` are parsed again with the precedence of `TypeScriptParser.g4`, where `|` binds
//! tighter than `&` and `keyof T[]` is `(keyof T)[]`.
//!
//! Here: the flattened element `T`, `type_` and `type_annotation`. `union` climbs the precedence of
//! the operators, `predicates` reads `x is T` and `asserts`, `primary` the children of a primary
//! type (and `infer`), `reference` and `generics` names, type arguments and parameters, `callable`
//! conditional, function and constructor types, `tuple`, `query` (`typeof`), `import`, `template`,
//! `mapped` and `members` the object-like types.

use super::builder::{B, ch};
use super::node::{J, r};
use std::collections::VecDeque;
use tree_sitter::Node;

/// One element of a flattened type.
enum T {
    /// The children of a complete `primaryType`.
    Atom(Vec<J>),
    /// `keyof`: its operand binds tighter than `[]`.
    KeyOf(J),
    /// `readonly`: `readonlyType` reads a whole `primaryType` after it.
    Readonly(J),
    /// `'[' primaryType? ']'` after a primary type.
    Array(Vec<J>),
    Union(J),
    Intersection(J),
}

mod callable;
mod generics;
mod import;
mod mapped;
mod members;
mod predicates;
mod primary;
mod query;
mod reference;
mod template;
mod tuple;
mod union;

impl B<'_, '_> {
    /// `typeAnnotation`: `':' type_`.
    pub(super) fn type_annotation(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        for c in &parts {
            match c.kind() {
                ":" => children.push(self.lit(*c)),
                "?:" => {
                    let s = c.start_byte();
                    children.push(self.tk("':'", s + 1, s + 2));
                }
                "asserts" => {
                    let mut items = VecDeque::new();
                    let atom = self.asserts(*c, &mut items);
                    items.push_front(T::Atom(atom));
                    children.push(r(self.src, "type_", vec![self.climb_union(&mut items, 0)]));
                }
                "type_predicate" => children.push(self.predicate_type(*c)),
                _ if c.is_named() => children.push(self.type_(*c)),
                _ => {}
            }
        }
        r(self.src, "typeAnnotation", children)
    }

    /// `type_`.
    pub(super) fn type_(&self, n: Node) -> J {
        match n.kind() {
            "conditional_type" => r(self.src, "type_", vec![self.conditional_type(n)]),
            "function_type" => r(self.src, "type_", vec![self.function_type(n)]),
            "constructor_type" => r(self.src, "type_", vec![self.constructor_type(n)]),
            "type_predicate" => self.predicate_type(n),
            _ => self.union_or_primary_type(n),
        }
    }

    fn union_or_primary_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        // A leading `|` or `&` sits before the union; tree-sitter keeps it in the
        // leftmost nested union.
        if let Some(leading) = self.leading_operator(n) {
            children.push(self.lit(leading));
        }
        children.push(self.uoip(n));
        r(self.src, "type_", children)
    }

    /// The `|` or `&` that opens a union or intersection, held by its leftmost nested type.
    fn leading_operator<'t>(&self, n: Node<'t>) -> Option<Node<'t>> {
        let mut first = n;
        while first.kind() == "union_type" || first.kind() == "intersection_type" {
            match ch(first).first() {
                Some(c) if !c.is_named() => return Some(*c),
                Some(c) => first = *c,
                None => return None,
            }
        }
        None
    }
}
