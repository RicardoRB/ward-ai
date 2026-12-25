//! The children of a `primaryType` that no operator reaches into: predefined, literal and `infer` types.

use super::super::builder::{B, ch, named};
use super::super::node::{J, r};
use tree_sitter::Node;
use std::collections::VecDeque;

impl B<'_, '_> {
    /// The children of a `primaryType` that no operator reaches into.
    pub(super) fn primary_children(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "parenthesized_type" => self.parenthesized_type(n),
            "predefined_type" => self.predefined(n),
            "literal_type" => self.literal_type(n),
            "this_type" => vec![self.tk("'this'", n.start_byte(), n.end_byte())],
            "function_type" | "constructor_type" | "conditional_type" => {
                // Only reachable inside parentheses in valid code; keep the whole type.
                vec![self.type_(n)]
            }
            _ => self.named_primary_children(n),
        }
    }

    /// The primary types that name or spell out something: references, imports, objects, tuples.
    fn named_primary_children(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "generic_type" | "nested_type_identifier" | "identifier" | "type_identifier" if self.masked_import(n) => {
                vec![self.import_type(n)]
            }
            "type_identifier" | "nested_type_identifier" | "generic_type" | "identifier" => {
                vec![self.type_reference(n)]
            }
            "member_expression" | "call_expression" => vec![self.import_type(n)],
            "object_type" => vec![self.object_type(n)],
            "tuple_type" => self.tuple(n),
            "type_query" => vec![self.type_query(n)],
            "template_literal_type" => vec![self.template_type(n)],
            "infer_type" => vec![self.infer_type(n)],
            "type_predicate" => self.predicate(n, &mut VecDeque::new()),
            "asserts" => self.asserts(n, &mut VecDeque::new()),
            _ => vec![self.t(n)],
        }
    }

    fn parenthesized_type(&self, n: Node) -> Vec<J> {
        // The parentheses of `[infer U extends A ? B : C]`, which the source has not.
        if let [open, inner, _] = ch(n)[..]
            && open.byte_range().is_empty()
        {
            return self.named_primary_children(inner);
        }
        ch(n)
            .into_iter()
            .map(|c| if c.is_named() { self.type_(c) } else { self.lit(c) })
            .collect()
    }

    pub(super) fn predefined(&self, n: Node) -> Vec<J> {
        let text = self.src.text(n);
        if text.starts_with("unique") {
            // `unique symbol`: two tokens.
            let s = n.start_byte();
            let sym = s + text.rfind("symbol").unwrap_or(0);
            return vec![r(self.src,
                "predefinedType",
                vec![
                    self.tk("'unique'", s, s + 6),
                    self.tk("'symbol'", sym, n.end_byte()),
                ],
            )];
        }
        let kind = self.word_kind(text);
        if kind == "Identifier" || matches!(text, "unknown" | "bigint") {
            // Not a token of its own: a type reference.
            return vec![r(self.src,
                "typeReference",
                vec![r(self.src,
                    "typeName",
                    vec![r(self.src,
                        "identifier",
                        vec![self.tk(&kind, n.start_byte(), n.end_byte())],
                    )],
                )],
            )];
        }
        vec![r(self.src,
            "predefinedType",
            vec![self.tk(&kind, n.start_byte(), n.end_byte())],
        )]
    }

    pub(super) fn literal_type(&self, n: Node) -> Vec<J> {
        let Some(inner) = named(n).into_iter().next() else {
            return vec![r(self.src, "predefinedType", vec![self.t(n)])];
        };
        let tokens = match inner.kind() {
            "unary_expression" => {
                let parts = ch(inner);
                vec![self.lit(parts[0]), self.t(parts[1])]
            }
            "undefined" => vec![self.tk("'undefined'", inner.start_byte(), inner.end_byte())],
            "null" => vec![self.tk("'null'", inner.start_byte(), inner.end_byte())],
            _ => vec![self.t(inner)],
        };
        vec![r(self.src, "predefinedType", tokens)]
    }

    pub(super) fn infer_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        let parts = ch(n);
        let mut i = 0;
        while i < parts.len() {
            let c = parts[i];
            match c.kind() {
                "infer" => children.push(self.lit(c)),
                "extends" => {
                    let mut constraint = vec![self.lit(c)];
                    if let Some(t) = parts.get(i + 1) {
                        constraint.push(self.type_(*t));
                        i += 1;
                    }
                    children.push(r(self.src, "constraint", constraint));
                }
                _ if c.is_named() => children.push(self.identifier(c)),
                _ => {}
            }
            i += 1;
        }
        r(self.src, "inferType", children)
    }
}
