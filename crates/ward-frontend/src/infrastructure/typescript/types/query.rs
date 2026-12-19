//! `typeof` type queries.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `typeQuery`: `'typeof' (importType | typeQueryExpression)`.
    pub(super) fn type_query(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(e) = parts.get(1) {
            if e.kind() == "identifier" || e.kind() == "this" {
                children.push(r(self.src, "typeQueryExpression", vec![self.identifier(*e)]));
            } else if e.kind() == "call_expression" || self.src.text(*e).starts_with("import") {
                children.push(self.import_type(*e));
            } else if e.kind() == "instantiation_expression" {
                // `typeof f<typeof x>`: the name, then its type arguments.
                let inner = ch(*e);
                let mut names = Vec::new();
                self.query_names(inner[0], &mut names);
                children.push(r(self.src, "typeQueryExpression", names));
                if let Some(args) = field(*e, "type_arguments").or_else(|| inner.get(1).copied()) {
                    children.push(self.type_generic(args));
                }
            } else {
                let mut names = Vec::new();
                self.query_names(*e, &mut names);
                children.push(r(self.src, "typeQueryExpression", names));
            }
        }
        r(self.src, "typeQuery", children)
    }

    pub(super) fn query_names(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "member_expression" || n.kind() == "nested_identifier" {
            for c in ch(n) {
                if c.kind() == "." {
                    out.push(self.lit(c));
                } else if c.kind() == "member_expression" || c.kind() == "nested_identifier" {
                    self.query_names(c, out);
                } else {
                    out.push(self.identifier_name(c));
                }
            }
        } else {
            out.push(self.identifier_name(n));
        }
    }
}
