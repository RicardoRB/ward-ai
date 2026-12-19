//! Tuple types and their elements.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `'[' tupleElementTypes? ']'` as the children of `TuplePrimType`.
    pub(super) fn tuple(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let mut list = Vec::new();
        for c in &parts[1..parts.len() - 1] {
            if c.kind() == "," {
                list.push(self.lit(*c));
            } else {
                list.push(self.tuple_element(*c));
            }
        }
        if !list.is_empty() {
            children.push(r(self.src, "tupleElementTypes", list));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        children
    }

    /// `tupleElementType`: `Ellipsis? (identifier '?'? ':')? type_ '?'?`.
    /// A tuple element with a name: `name?: T`, `...rest: T[]`.
    pub(super) fn named_tuple_element(&self, n: Node, children: &mut Vec<J>) {
        if let Some(name) = field(n, "name").or_else(|| field(n, "pattern")) {
            if name.kind() == "rest_pattern" {
                let parts = ch(name);
                children.push(self.lit(parts[0]));
                children.extend(parts.get(1).map(|id| self.identifier(*id)));
            } else {
                children.push(self.identifier(name));
            }
        }
        for c in ch(n) {
            match c.kind() {
                "?" => children.push(self.lit(c)),
                "type_annotation" => {
                    for p in ch(c).into_iter().filter(|p| p.is_named()) {
                        children.push(self.lit_colon(c));
                        children.push(self.type_(p));
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn tuple_element(&self, n: Node) -> J {
        let mut children = Vec::new();
        match n.kind() {
            "optional_parameter" | "required_parameter" => self.named_tuple_element(n, &mut children),
            "optional_type" => {
                let parts = ch(n);
                children.push(self.type_(parts[0]));
                children.push(self.lit(parts[1]));
            }
            "rest_type" => {
                let parts = ch(n);
                children.push(self.lit(parts[0]));
                if let Some(t) = parts.get(1) {
                    children.push(self.type_(*t));
                }
            }
            _ => children.push(self.type_(n)),
        }
        r(self.src, "tupleElementType", children)
    }

    pub(super) fn lit_colon(&self, annotation: Node) -> J {
        let first = ch(annotation)[0];
        self.lit(first)
    }
}
