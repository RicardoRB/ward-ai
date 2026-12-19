//! Mapped types.

use super::super::builder::{B, ch, field, named};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn mapped_type(&self, n: Node, sig: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" | ";" | "," => children.push(self.lit(c)),
                _ if c.id() == sig.id() => children.extend(self.mapped_parts(c)),
                _ => {}
            }
        }
        r(self.src, "mappedType", children)
    }

    pub(super) fn mapped_parts(&self, sig: Node) -> Vec<J> {
        let mut out = Vec::new();
        let parts = ch(sig);
        let mut modifier = Vec::new();
        for c in &parts {
            match c.kind() {
                "+" | "-" | "readonly" if !out.iter().any(|_: &J| true) => {
                    modifier.push(self.lit(*c))
                }
                "[" => {
                    if !modifier.is_empty() {
                        out.push(r(self.src, "mappedTypeModifier", std::mem::take(&mut modifier)));
                    }
                    out.push(self.lit(*c));
                }
                "]" => out.push(self.lit(*c)),
                "mapped_type_clause" => self.mapped_clause(*c, &mut out),
                "opting_type_annotation" | "omitting_type_annotation" | "adding_type_annotation" => {
                    self.mapped_optional(*c, &mut out);
                }
                "type_annotation" => out.push(self.type_annotation(*c)),
                "?" => out.push(r(self.src, "mappedTypeOptional", vec![self.lit(*c)])),
                _ => {}
            }
        }
        out
    }

    pub(super) fn mapped_clause(&self, c: Node, out: &mut Vec<J>) {
        for p in ch(c) {
            match p.kind() {
                "in" | "as" => out.push(self.lit(p)),
                _ if field(c, "name") == Some(p) => out.push(self.identifier(p)),
                _ if p.is_named() => out.push(self.type_(p)),
                _ => {}
            }
        }
    }

    /// `?:`, `-?:` or `+?:`: the optional marker, then the annotation.
    pub(super) fn mapped_optional(&self, c: Node, out: &mut Vec<J>) {
        let text = self.src.text(c);
        let s = c.start_byte();
        let q = text.find('?').unwrap_or(0);
        let mut opt = Vec::new();
        if q > 0 {
            opt.push(self.tk(&format!("'{}'", &text[..1]), s, s + 1));
        }
        opt.push(self.tk("'?'", s + q, s + q + 1));
        out.push(r(self.src, "mappedTypeOptional", opt));
        let mut ann = vec![self.tk("':'", s + q + 1, s + q + 2)];
        ann.extend(named(c).first().map(|t| self.type_(*t)));
        out.push(r(self.src, "typeAnnotation", ann));
    }
}
