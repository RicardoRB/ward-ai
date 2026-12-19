//! Template literal types.

use super::super::builder::{B, ch, named};
use super::super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `templateStringType`.
    pub(super) fn template_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        let mut pos = n.start_byte();
        for c in ch(n) {
            if c.kind() == "template_type" {
                self.template_type_text(pos, c.start_byte(), &mut children);
                let mut atom = vec![self.tk(
                    "TemplateStringStartExpression",
                    c.start_byte(),
                    c.start_byte() + 2,
                )];
                if let Some(t) = named(c).first() {
                    atom.push(self.type_(*t));
                }
                atom.push(self.tk("TemplateCloseBrace", c.end_byte() - 1, c.end_byte()));
                children.push(r(self.src, "templateStringTypeAtom", atom));
                pos = c.end_byte();
            }
        }
        self.template_type_text(pos, n.end_byte(), &mut children);
        r(self.src, "templateStringType", children)
    }

    pub(super) fn template_type_text(&self, s: usize, e: usize, out: &mut Vec<J>) {
        let text = &self.src.text[s..e];
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let at = s + i;
            if c == '`' {
                out.push(self.tk("BackTick", at, at + 1));
            } else if c == '\\' {
                let next = chars.next().map_or(at + 1, |(j, d)| s + j + d.len_utf8());
                out.push(r(self.src,
                    "templateStringTypeAtom",
                    vec![self.tk("TemplateStringEscapeAtom", at, next)],
                ));
            } else {
                out.push(r(self.src,
                    "templateStringTypeAtom",
                    vec![self.tk("TemplateStringAtom", at, at + c.len_utf8())],
                ));
            }
        }
    }
}
