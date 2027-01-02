//! Unions, intersections and the postfix and prefix operators of a type, flattened and parsed again by precedence.

use super::super::builder::{B, ch};
use super::super::node::{J, r};
use tree_sitter::Node;
use std::collections::VecDeque;
use super::T;
use ward_frontend_core::infrastructure::source::Src;

const KEYOF_PREC: u32 = 91;
const ARRAY_PREC: u32 = 87;
const UNION_PREC: u32 = 99;
const INTERSECTION_PREC: u32 = 98;

fn primary(src: &Src, children: Vec<J>) -> J {
    r(src, "primaryType", children)
}

impl B<'_, '_> {
    /// `unionOrIntersectionOrPrimaryType`.
    pub(super) fn uoip(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        self.climb_union(&mut items, 0)
    }

    /// A `primaryType` alone, as the operand of `is`, `keyof` or an index.
    pub(in crate::infrastructure::typescript) fn primary_type(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        self.climb_primary(&mut items, 0)
    }

    pub(super) fn climb_union(&self, items: &mut VecDeque<T>, min: u32) -> J {
        let mut left = r(self.src,
            "unionOrIntersectionOrPrimaryType",
            vec![self.climb_primary(items, 0)],
        );
        loop {
            let prec = match items.front() {
                Some(T::Union(_)) => UNION_PREC,
                Some(T::Intersection(_)) => INTERSECTION_PREC,
                _ => break,
            };
            if prec < min {
                break;
            }
            let op = match items.pop_front() {
                Some(T::Union(j) | T::Intersection(j)) => j,
                _ => break,
            };
            let right = self.climb_union(items, prec + 1);
            left = r(self.src, "unionOrIntersectionOrPrimaryType", vec![left, op, right]);
        }
        left
    }

    pub(super) fn climb_primary(&self, items: &mut VecDeque<T>, min: u32) -> J {
        let mut left = match items.pop_front() {
            Some(T::Atom(children)) => primary(self.src, children),
            Some(T::KeyOf(tok)) => primary(self.src, vec![tok, self.climb_primary(items, KEYOF_PREC)]),
            Some(T::Readonly(tok)) => primary(self.src, vec![r(self.src,
                "readonlyType",
                vec![tok, self.climb_primary(items, 0)],
            )]),
            _ => primary(self.src, Vec::new()),
        };
        while matches!(items.front(), Some(T::Array(_))) && ARRAY_PREC >= min {
            if let Some(T::Array(tokens)) = items.pop_front() {
                let mut children = vec![left];
                children.extend(tokens);
                left = primary(self.src, children);
            }
        }
        left
    }

    pub(super) fn flat_type(&self, n: Node, out: &mut VecDeque<T>) {
        match n.kind() {
            "union_type" | "intersection_type" => self.flat_operator_type(n, out),
            "array_type" => {
                let parts = ch(n);
                self.flat_type(parts[0], out);
                out.push_back(T::Array(parts[1..].iter().map(|c| self.lit(*c)).collect()));
            }
            "lookup_type" => {
                let parts = ch(n);
                self.flat_type(parts[0], out);
                let tokens = parts[1..]
                    .iter()
                    .map(|c| if c.is_named() { self.primary_type(*c) } else { self.lit(*c) })
                    .collect();
                out.push_back(T::Array(tokens));
            }
            "index_type_query" => {
                let parts = ch(n);
                out.push_back(T::KeyOf(self.lit(parts[0])));
                if let Some(t) = parts.get(1) {
                    self.flat_type(*t, out);
                }
            }
            "readonly_type" => {
                let parts = ch(n);
                out.push_back(T::Readonly(self.lit(parts[0])));
                if let Some(t) = parts.get(1) {
                    self.flat_type(*t, out);
                }
            }
            _ => out.push_back(T::Atom(self.primary_children(n))),
        }
    }

    /// A union or an intersection: its operands and the operators between them.
    pub(super) fn flat_operator_type(&self, n: Node, out: &mut VecDeque<T>) {
        let union = n.kind() == "union_type";
        let parts = ch(n);
        let leading = parts.first().is_some_and(|c| !c.is_named());
        for (i, c) in parts.iter().enumerate() {
            if c.is_named() {
                self.flat_type(*c, out);
            } else if i != 0 || !leading {
                let tok = self.lit(*c);
                out.push_back(if union { T::Union(tok) } else { T::Intersection(tok) });
            }
        }
    }
}
