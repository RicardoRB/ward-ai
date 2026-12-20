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
        self.template_atoms(s, e, "templateStringTypeAtom", out);
    }
}
