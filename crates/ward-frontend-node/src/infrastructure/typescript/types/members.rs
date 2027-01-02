//! Object types and their members: property, method, call, construct and index signatures.

use super::super::builder::{B, ch, field};
use super::super::node::{J, SPLICE, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `objectType` or `mappedType`.
    pub(in crate::infrastructure::typescript) fn object_type(&self, n: Node) -> J {
        let parts = ch(n);
        if let Some(mapped) = parts.iter().find(|c| {
            c.kind() == "index_signature"
                && ch(**c).iter().any(|x| x.kind() == "mapped_type_clause")
        }) {
            return self.mapped_type(n, *mapped);
        }
        let mut children = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len().saturating_sub(1)];
        if !inner.is_empty() {
            let mut list = Vec::new();
            let mut trailing = None;
            for (i, c) in inner.iter().enumerate() {
                // A `;` over blanks is one `separate_generic_signature` put in the parse text.
                if c.kind() == ";" && !self.is_semicolon(*c) {
                    continue;
                }
                if matches!(c.kind(), ";" | ",") {
                    if i == inner.len() - 1 {
                        trailing = Some(self.lit(*c));
                    } else {
                        list.push(self.lit(*c));
                    }
                } else {
                    list.push(self.type_member(*c));
                }
            }
            let mut body = vec![r(self.src, "typeMemberList", list)];
            body.extend(trailing);
            children.push(r(self.src, "typeBody", body));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        r(self.src, "objectType", children)
    }

    pub(super) fn type_member(&self, n: Node) -> J {
        let inner = match n.kind() {
            "property_signature" => self.property_signature(n),
            "method_signature" => self.method_signature(n),
            "call_signature" => self.call_signature(n),
            "construct_signature" => self.construct_signature(n),
            "index_signature" => self.index_signature(n),
            _ => self.t(n),
        };
        r(self.src, "typeMember", vec![inner])
    }

    pub(super) fn property_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "readonly" | "?" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                _ => {}
            }
        }
        r(self.src, "propertySignatur", children)
    }

    pub(super) fn method_signature(&self, n: Node) -> J {
        let parts = ch(n);
        match parts.iter().find(|c| matches!(c.kind(), "get" | "set")) {
            Some(acc) => self.accessor_signature(n, *acc, &parts),
            None => self.plain_method_signature(n, parts),
        }
    }

    /// `get x(): T` and `set x(v)` members of a type.
    fn accessor_signature(&self, n: Node, acc: Node, parts: &[Node]) -> J {
        let mut children = Vec::new();
        let mut head = vec![self.lit(acc)];
        if let Some(name) = field(n, "name") {
            head.push(self.class_element_name(name));
        }
        let role = if acc.kind() == "get" { "getter" } else { "setter" };
        children.push(r(self.src, role, head));
        for c in parts {
            match c.kind() {
                "formal_parameters" => children.extend(self.call_parameters(*c)),
                "type_annotation" => children.push(self.type_annotation(*c)),
                _ => {}
            }
        }
        J::R(SPLICE, children)
    }

    fn plain_method_signature(&self, n: Node, parts: Vec<Node>) -> J {
        let mut children = Vec::new();
        let mut sig = Vec::new();
        for c in parts {
            match c.kind() {
                "?" => children.push(self.lit(c)),
                "type_parameters" => sig.push(self.type_parameters(c)),
                "formal_parameters" => sig.extend(self.call_parameters(c)),
                "type_annotation" | "type_predicate_annotation" | "asserts_annotation" => {
                    sig.push(self.type_annotation(c));
                }
                _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                _ => {}
            }
        }
        children.push(r(self.src, "callSignature", sig));
        r(self.src, "methodSignature", children)
    }

    /// `callSignature`.
    pub(in crate::infrastructure::typescript) fn call_signature(&self, n: Node) -> J {
        let mut sig = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "type_parameters" => sig.push(self.type_parameters(c)),
                "formal_parameters" => sig.extend(self.call_parameters(c)),
                "type_annotation" | "type_predicate_annotation" | "asserts_annotation" => {
                    sig.push(self.type_annotation(c));
                }
                _ => {}
            }
        }
        r(self.src, "callSignature", sig)
    }

    pub(super) fn construct_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ => {}
            }
        }
        r(self.src, "constructSignature", children)
    }

    /// `indexSignature`: `ReadOnly? '[' identifier ':' type_ ']' typeAnnotation`.
    pub(in crate::infrastructure::typescript) fn index_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "readonly" | "[" | "]" | ":" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ if field(n, "index_type") == Some(c) => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "indexSignature", children)
    }
}
