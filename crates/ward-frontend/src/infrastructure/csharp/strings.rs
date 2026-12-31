//! Interpolated strings: the lexer splits them into start, middle and end tokens around each
//! interpolation, and wraps the text of each part in `〔` and `〕`.

use super::builder::{B, ch, is_value};
use super::expressions::Lv;
use super::node::{J, r};
use tree_sitter::Node;

/// The text of a wrapped token, as `CSharpLexerBase.wrapToken` writes it.
fn wrapped(text: &str) -> String {
    format!("〔{}〕", text.replace('〕', "〕〕"))
}

impl B<'_, '_> {
    fn part(&self, kind: &str, s: usize, e: usize) -> J {
        J::W(
            self.src.tok(kind, s, e),
            wrapped(&self.src.text[s..e]),
        )
    }

    /// Whether the string `n` is the `""` of an empty interpolated string, whose `$` the parse
    /// text left out (`recovery.rs`).
    pub(super) fn is_empty_interpolated(&self, n: Node) -> bool {
        self.text(n) == "\"\"" && self.src.text[..n.start_byte()].ends_with('$')
    }

    /// The `interpolated_string_expression` rule, or a raw interpolated string's `literal`.
    pub(super) fn interpolated(&self, n: Node) -> J {
        self.interpolated_between(n, n.start_byte())
    }

    /// [`Self::interpolated`] for the string of node `n` whose text starts at byte `from`.
    pub(super) fn interpolated_between(&self, n: Node, from: usize) -> J {
        let text = &self.src.text[from..n.end_byte()];
        let prefix: String = text.chars().take_while(|c| *c == '$' || *c == '@').collect();
        if text[prefix.len()..].starts_with("\"\"\"") {
            return r(self.src,
                "literal",
                vec![self.tk("Interpolated_Raw_String", n.start_byte(), n.end_byte())],
            );
        }
        let verbatim = prefix.contains('@');
        let (start, mid, end, format, kind, hole) = if verbatim {
            (
                "Interpolated_Verbatim_String_Start",
                "Interpolated_Verbatim_String_Mid",
                "Interpolated_Verbatim_String_End",
                "Verbatim_Interpolation_Format",
                "interpolated_verbatim_string_expression",
                "verbatim_interpolation",
            )
        } else {
            (
                "Interpolated_Regular_String_Start",
                "Interpolated_Regular_String_Mid",
                "Interpolated_Regular_String_End",
                "Regular_Interpolation_Format",
                "interpolated_regular_string_expression",
                "regular_interpolation",
            )
        };
        let body_start = from + prefix.len() + 1;
        let body_end = n.end_byte() - 1;
        let mut out = vec![self.part(start, from, body_start)];
        let mut cursor = body_start;
        for c in ch(n).into_iter().filter(|c| c.kind() == "interpolation") {
            if c.start_byte() > cursor {
                out.push(self.part(mid, cursor, c.start_byte()));
            }
            let parts = ch(c);
            out.push(self.tk("'{'", c.start_byte(), c.start_byte() + 1));
            out.push(self.interpolation(&parts, hole, format));
            out.push(self.tk("'}'", c.end_byte() - 1, c.end_byte()));
            cursor = c.end_byte();
        }
        if body_end > cursor {
            out.push(self.part(mid, cursor, body_end));
        }
        out.push(self.part(end, body_end, n.end_byte()));
        r(self.src, "interpolated_string_expression", vec![r(self.src, kind, out)])
    }

    fn interpolation(&self, parts: &[Node], kind: &'static str, format: &str) -> J {
        let mut out = Vec::new();
        for &p in parts {
            match p.kind() {
                "interpolation_alignment_clause" => {
                    let inner = ch(p);
                    out.push(self.t(inner[0]));
                    out.push(r(self.src,
                        "interpolation_minimum_width",
                        vec![self.constant_expression(inner[1])],
                    ));
                }
                "interpolation_format_clause" => {
                    out.push(self.part(format, p.start_byte(), p.end_byte()));
                }
                "interpolation_brace" | "{" | "}" => {}
                _ if is_value(p) => out.push(self.expr_at(p, Lv::Expr)),
                _ => {}
            }
        }
        r(self.src, kind, out)
    }
}
