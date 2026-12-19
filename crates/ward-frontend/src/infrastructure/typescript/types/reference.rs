//! Type references and dotted names.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `typeReference`: `typeName typeGeneric?`.
    pub(in crate::infrastructure::typescript) fn type_reference(&self, n: Node) -> J {
        let (name, args) = if n.kind() == "generic_type" {
            (field(n, "name").unwrap_or(n), field(n, "type_arguments"))
        } else {
            (n, None)
        };
        let mut children = vec![self.type_name(name)];
        if let Some(a) = args {
            children.push(self.type_generic(a));
        }
        r(self.src, "typeReference", children)
    }

    /// `typeName`: an identifier, or a `namespaceName` when dotted.
    pub(super) fn type_name(&self, n: Node) -> J {
        if n.kind() == "nested_type_identifier" || n.kind() == "member_expression" {
            r(self.src, "typeName", vec![self.namespace_name(n)])
        } else {
            r(self.src, "typeName", vec![self.identifier(n)])
        }
    }

    /// `namespaceName`: `identifier ('.'+ identifier)*`.
    pub(in crate::infrastructure::typescript) fn namespace_name(&self, n: Node) -> J {
        let mut children = Vec::new();
        self.dotted(n, &mut children);
        r(self.src, "namespaceName", children)
    }

    pub(super) fn dotted(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "nested_type_identifier" | "member_expression" | "nested_identifier" => {
                for c in ch(n) {
                    if c.kind() == "." {
                        out.push(self.lit(c));
                    } else {
                        self.dotted(c, out);
                    }
                }
            }
            _ => out.push(self.identifier(n)),
        }
    }
}
