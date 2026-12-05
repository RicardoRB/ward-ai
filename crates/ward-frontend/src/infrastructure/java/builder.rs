//! The builder: tokens and the helpers every part shares.

use crate::infrastructure::antlr_tree::{Comment, J, r};
use crate::infrastructure::source::{Src, Tok};
use tree_sitter::Node;
use ward_analysis_api::domain::ir::Span;

/// Identifiers the Java lexer reads as keyword tokens.
pub(super) const CONTEXTUAL: &[&str] = &[
    "module",
    "open",
    "requires",
    "exports",
    "opens",
    "to",
    "uses",
    "provides",
    "when",
    "with",
    "transitive",
    "yield",
    "sealed",
    "permits",
    "record",
    "var",
];

pub(super) const MODIFIER_ONLY: &[&str] = &["native", "synchronized", "transient", "volatile"];

pub(super) const CLASS_MODIFIERS: &[&str] = &[
    "public",
    "protected",
    "private",
    "static",
    "abstract",
    "final",
    "strictfp",
    "sealed",
    "non-sealed",
    "native",
    "synchronized",
    "transient",
    "volatile",
];

pub(super) fn ch(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor)
        .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
        .collect()
}

pub(super) fn is_annotation(n: Node) -> bool {
    matches!(n.kind(), "marker_annotation" | "annotation")
}

pub(super) fn is_decl(n: Node) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    )
}

pub(super) fn int_kind(text: &str) -> &'static str {
    let t = text.trim_end_matches(['l', 'L']).to_ascii_lowercase();
    if t.starts_with("0x") {
        "HEX_LITERAL"
    } else if t.starts_with("0b") {
        "BINARY_LITERAL"
    } else if t.starts_with('0') && t.len() > 1 {
        "OCT_LITERAL"
    } else {
        "DECIMAL_LITERAL"
    }
}

/// One segment of a dotted type name: the dot before it, its annotations, name and type arguments.
pub(super) struct Seg<'t> {
    pub(super) dot: Option<Node<'t>>,
    pub(super) annos: Vec<Node<'t>>,
    pub(super) id: Node<'t>,
    pub(super) targs: Option<Node<'t>>,
}

pub(super) struct B<'s, 'a> {
    pub(super) src: &'s Src<'a>,
    pub(super) leaves: Vec<(usize, usize)>,
}

impl B<'_, '_> {
    /// A comment between `s` and `e`, with the span `SyntaxSpans.comment` gives it (columns count
    /// UTF-16 units, as Java's `String.length` does).
    pub(super) fn comment(&self, s: usize, e: usize) -> Comment {
        // LINE_COMMENT stops before \r; tree-sitter keeps it.
        let text = self.src.text[s..e].trim_end_matches('\r');
        let (line, col) = self.src.pos(s);
        let newlines = text.matches('\n').count();
        let end_col = match text.rfind('\n') {
            None => col + text.encode_utf16().count(),
            Some(after) => text[after + 1..].encode_utf16().count().max(1),
        };
        let start = self.src.u16[s];
        let end = start + i64::try_from(text.chars().count()).unwrap_or(0);
        let span = Span::new(
            line,
            col + 1,
            line + newlines,
            end_col,
            usize::try_from(start).unwrap_or(0),
            usize::try_from(end).unwrap_or(0),
        )
        .unwrap_or(Span::NOWHERE);
        Comment {
            start,
            span,
            text: text.to_string(),
        }
    }

    pub(super) fn eof(&self) -> Tok {
        let len = self.src.text.len();
        let (line, col) = self.src.pos(len);
        Tok {
            kind: "EOF".into(),
            line,
            col,
            start: self.src.u16[len],
            stop: self.src.u16[len] - 1,
            eof: true,
        }
    }

    /// An empty rule whose start token is the first token at or after `byte`.
    pub(super) fn empty(&self, kind: &'static str, byte: usize) -> J {
        let i = self.leaves.partition_point(|&(s, _)| s < byte);
        let tok = match self.leaves.get(i) {
            Some(&(s, e)) => self.src.tok(String::new(), s, e),
            None => self.eof(),
        };
        J::E(kind, tok)
    }

    pub(super) fn tk(&self, kind: &str, s: usize, e: usize) -> J {
        J::T(self.src.tok(kind.to_string(), s, e))
    }

    pub(super) fn t(&self, n: Node) -> J {
        let text = self.src.text(n);
        let kind: String = match n.kind() {
            "identifier" | "type_identifier" => {
                if CONTEXTUAL.contains(&text) || text == "super" || text == "this" {
                    format!("'{text}'")
                } else {
                    "IDENTIFIER".into()
                }
            }
            "underscore_pattern" => "IDENTIFIER".into(),
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => int_kind(text).into(),
            "decimal_floating_point_literal" => "FLOAT_LITERAL".into(),
            "hex_floating_point_literal" => "HEX_FLOAT_LITERAL".into(),
            "true" | "false" => "BOOL_LITERAL".into(),
            "character_literal" => "CHAR_LITERAL".into(),
            "string_literal" => if text.starts_with("\"\"\"") {
                "TEXT_BLOCK"
            } else {
                "STRING_LITERAL"
            }
            .into(),
            "null_literal" => "'null'".into(),
            "asterisk" => "'*'".into(),
            _ => format!("'{text}'"),
        };
        J::T(self.src.tok(kind, n.start_byte(), n.end_byte()))
    }

    /// Tokens of a node that ANTLR lexes as several: shift operators and `@interface`.
    pub(super) fn op(&self, n: Node) -> Vec<J> {
        let (s, e) = (n.start_byte(), n.end_byte());
        match self.src.text(n) {
            "<<" | ">>" | ">>>" => (s..e)
                .map(|i| self.tk(&format!("'{}'", &self.src.text[i..i + 1]), i, i + 1))
                .collect(),
            "@interface" => vec![self.tk("'@'", s, s + 1), self.tk("'interface'", s + 1, e)],
            _ => vec![self.t(n)],
        }
    }

    pub(super) fn ident(&self, n: Node) -> J {
        r("identifier", vec![self.t(n)])
    }
}
