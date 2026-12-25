//! Type arguments and type parameters of a type.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `typeGeneric`: `'<' typeArgumentList typeGeneric? '>'`.
    pub(in crate::infrastructure::typescript) fn type_generic(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    children.push(r(self.src, "typeArgumentList", std::mem::take(&mut list)));
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                _ => list.push(r(self.src, "typeArgument", vec![self.type_(*c)])),
            }
        }
        r(self.src, "typeGeneric", children)
    }

    /// `typeArguments`: `'<' typeArgumentList? '>'`.
    pub(in crate::infrastructure::typescript) fn type_arguments(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    if !list.is_empty() {
                        children.push(r(self.src, "typeArgumentList", std::mem::take(&mut list)));
                    }
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                _ => list.push(r(self.src, "typeArgument", vec![self.type_(*c)])),
            }
        }
        r(self.src, "typeArguments", children)
    }

    /// `typeParameters`: `'<' typeParameterList? '>'`.
    pub(in crate::infrastructure::typescript) fn type_parameters(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    if !list.is_empty() {
                        children.push(r(self.src, "typeParameterList", std::mem::take(&mut list)));
                    }
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                // The conjured name of `<>`.
                _ if c.child(0).is_some_and(|name| name.is_missing()) => {}
                _ => list.push(self.type_parameter(*c)),
            }
        }
        r(self.src, "typeParameters", children)
    }

    pub(super) fn type_parameter(&self, n: Node) -> J {
        let mut children = self.masked_variance(n);
        for c in ch(n) {
            match c.kind() {
                "const" => {
                    children.push(r(self.src, "typeParameterModifier", vec![r(self.src, "constModifier", vec![self.lit(c)])]));
                    let next = c.next_sibling().map_or(n.end_byte(), |next| next.start_byte());
                    children.extend(self.variance_words(c.end_byte(), next));
                }
                "in" | "out" => children.push(r(self.src,
                    "typeParameterModifier",
                    vec![r(self.src, "varianceModifier", vec![self.lit(c)])],
                )),
                "constraint" => children.push(self.constraint(c)),
                "default_type" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    if let Some(t) = parts.get(1) {
                        children.push(r(self.src, "typeArgument", vec![self.type_(*t)]));
                    }
                }
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r(self.src, "typeParameter", children)
    }

    /// The `varianceModifier`s of `n` that the parser read as spaces (see `mask_variance_modifiers`):
    /// the `in` and `out` words between the `<` or `,` before `n` and its name.
    pub(super) fn masked_variance(&self, n: Node) -> Vec<J> {
        let Some(from) = n.prev_sibling().map(|p| p.end_byte()) else {
            return Vec::new();
        };
        self.variance_words(from, n.start_byte())
    }

    /// A `varianceModifier` for each `in` and `out` between two tokens, at `from..to`.
    fn variance_words(&self, from: usize, to: usize) -> Vec<J> {
        let Some(gap) = self.src.text.get(from..to) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut at = 0;
        while at < gap.len() {
            let rest = &gap[at..];
            if let Some(body) = rest.strip_prefix("/*") {
                at += 2 + body.find("*/").map_or(body.len(), |end| end + 2);
                continue;
            }
            let len = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
            let name = &rest[..len];
            if matches!(name, "in" | "out") {
                let token = self.tk(&format!("'{name}'"), from + at, from + at + len);
                found.push(r(self.src, "typeParameterModifier", vec![r(self.src, "varianceModifier", vec![token])]));
            }
            at += len.max(rest.chars().next().map_or(1, char::len_utf8));
        }
        found
    }

    /// `constraint`: `'extends' type_`.
    pub(super) fn constraint(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(t) = parts.get(1) {
            children.push(self.type_(*t));
        }
        r(self.src, "constraint", children)
    }
}
