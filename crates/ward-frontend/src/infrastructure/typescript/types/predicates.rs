//! Type predicates: `x is T`, `asserts x` and their operands.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;
use std::collections::VecDeque;
use super::T;

impl B<'_, '_> {
    pub(super) fn predicate_type(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        let atom = self.predicate(n, &mut items);
        items.push_front(T::Atom(atom));
        let inner = self.climb_union(&mut items, 0);
        r(self.src, "type_", vec![inner])
    }

    /// `x is T` as `RedefinitionOfType`; what follows its `primaryType` goes to `rest`.
    pub(super) fn predicate(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "is" => children.push(self.lit(c)),
                "this" => children.push(self.lit(c)),
                _ if field(n, "name") == Some(c) => {
                    let name = self.src.text(c);
                    if name == "this" || name == "module" {
                        children.push(self.t(c));
                    } else {
                        children.push(r(self.src,
                            "typeReference",
                            vec![r(self.src, "typeName", vec![self.identifier(c)])],
                        ));
                    }
                }
                _ if field(n, "type") == Some(c) => children.extend(self.predicate_target(c, rest)),
                _ => {}
            }
        }
        children
    }

    /// The `('|' | '&')? primaryType` after `is`; the rest of a union goes to `rest`.
    pub(super) fn predicate_target(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut v = Vec::new();
        let mut first = n;
        while matches!(first.kind(), "union_type" | "intersection_type") {
            match first.child(0) {
                Some(c) if !c.is_named() => {
                    v.push(self.lit(c));
                    break;
                }
                Some(c) => first = c,
                None => break,
            }
        }
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        v.push(self.climb_primary(&mut items, 0));
        rest.extend(items);
        v
    }

    /// `asserts x` or `asserts x is T` as `AssertsPrimType`.
    pub(super) fn asserts(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "asserts" => children.push(self.lit(c)),
                "type_predicate" => {
                    for p in ch(c) {
                        match p.kind() {
                            "is" => children.push(self.lit(p)),
                            _ if field(c, "name") == Some(p) => {
                                children.push(self.assert_subject(p))
                            }
                            _ if field(c, "type") == Some(p) => {
                                children.extend(self.predicate_target(p, rest));
                            }
                            _ => {}
                        }
                    }
                }
                _ if c.is_named() => children.push(self.assert_subject(c)),
                _ => {}
            }
        }
        children
    }

    pub(super) fn assert_subject(&self, n: Node) -> J {
        if self.src.text(n) == "this" {
            self.tk("'this'", n.start_byte(), n.end_byte())
        } else {
            r(self.src,
                "typeReference",
                vec![r(self.src, "typeName", vec![self.identifier(n)])],
            )
        }
    }
}
