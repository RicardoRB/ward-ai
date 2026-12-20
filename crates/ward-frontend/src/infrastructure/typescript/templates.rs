//! Template literals: every character outside a substitution is a token of its own.

use super::builder::{B, ch};
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `templateStringLiteral`: every character outside a substitution is a token of its own.
    pub(super) fn template(&self, n: Node) -> J {
        let mut children = Vec::new();
        let parts = ch(n);
        let mut pos = n.start_byte();
        for c in &parts {
            if c.kind() == "template_substitution" {
                self.template_text(pos, c.start_byte(), &mut children);
                let sub = ch(*c);
                let mut atom = vec![self.tk(
                    "TemplateStringStartExpression",
                    c.start_byte(),
                    c.start_byte() + 2,
                )];
                if let Some(e) = sub.iter().find(|x| x.is_named()) {
                    atom.push(self.expr(*e));
                }
                atom.push(self.tk("TemplateCloseBrace", c.end_byte() - 1, c.end_byte()));
                children.push(r(self.src, "templateStringAtom", atom));
                pos = c.end_byte();
            }
        }
        self.template_text(pos, n.end_byte(), &mut children);
        r(self.src, "templateStringLiteral", children)
    }

    /// The characters of template text between `s` and `e`, with the backticks at either end.
    fn template_text(&self, s: usize, e: usize, out: &mut Vec<J>) {
        self.template_atoms(s, e, "templateStringAtom", out);
    }

    /// The characters of template text between `s` and `e`, each in a node of kind `atom`, with the
    /// backticks at either end as tokens of their own.
    pub(super) fn template_atoms(&self, s: usize, e: usize, atom: &'static str, out: &mut Vec<J>) {
        let text = &self.src.text[s..e];
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let at = s + i;
            if c == '`' {
                out.push(self.tk("BackTick", at, at + 1));
            } else if c == '\\' {
                let next = chars.next().map_or(at + 1, |(j, d)| s + j + d.len_utf8());
                out.push(r(self.src, atom, vec![self.tk("TemplateStringEscapeAtom", at, next)]));
            } else {
                out.push(r(self.src, atom, vec![self.tk("TemplateStringAtom", at, at + c.len_utf8())]));
            }
        }
    }
}
