//! The builder: tokens and the helpers every part shares.

use super::node::{Comment, J, r};
use crate::infrastructure::source::{Src, Tok};
use tree_sitter::Node;
use ward_analysis_api::domain::ir::Span;

/// The contextual keywords of `CSharpParser.g4`: the lexer reads each as its own token.
pub(super) const CONTEXTUAL: &[&str] = &[
    "add",
    "alias",
    "ascending",
    "async",
    "await",
    "by",
    "descending",
    "dynamic",
    "equals",
    "from",
    "get",
    "global",
    "group",
    "into",
    "join",
    "let",
    "nameof",
    "notnull",
    "on",
    "orderby",
    "partial",
    "remove",
    "select",
    "set",
    "unmanaged",
    "value",
    "var",
    "when",
    "where",
    "yield",
    "record",
    "init",
    "with",
    "and",
    "or",
    "not",
    "required",
    "file",
    "field",
    "scoped",
    "extension",
    "allows",
];

pub(super) fn is_comment(n: Node) -> bool {
    n.kind() == "comment"
}

/// The children of `n` without comments.
pub(super) fn ch(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor).filter(|c| !is_comment(*c)).collect()
}

/// The named children of `n` without comments.
pub(super) fn named(n: Node) -> Vec<Node> {
    ch(n).into_iter().filter(|c| is_value(*c)).collect()
}

/// Whether `n` is a named node or `this` and `base`, which tree-sitter leaves anonymous.
pub(super) fn is_value(n: Node) -> bool {
    n.is_named() || matches!(n.kind(), "this" | "base")
}

/// The child of `n` in field `name`.
pub(super) fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}

/// Whether `n` is the anonymous token `text`.
pub(super) fn is_tok(n: Node, text: &str) -> bool {
    !n.is_named() && n.kind() == text
}

/// The tree-sitter kinds that are one token of the C# lexer.
pub(super) fn is_leaf_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "string_literal"
            | "verbatim_string_literal"
            | "raw_string_literal"
            | "character_literal"
            | "predefined_type"
            | "integer_literal"
            | "real_literal"
            | "boolean_literal"
            | "null_literal"
            | "implicit_type"
    )
}

pub(super) struct B<'s, 'a> {
    pub(super) src: &'s Src<'a>,
    pub(super) leaves: Vec<(usize, usize)>,
    /// The constants of `is` tests that hold operators the grammar applies to the whole test.
    pub(super) split: std::cell::RefCell<std::collections::HashSet<usize>>,
    /// Built expressions that replace a node, by node id.
    pub(super) spliced:
        std::cell::RefCell<std::collections::HashMap<usize, (J, super::expressions::Lv)>>,
}

impl B<'_, '_> {
    /// A comment or skipped section between `s` and `e`, with the span `SyntaxSpans.comment` gives
    /// it (the end column counts UTF-16 units, as Java's `String.length` does).
    pub(super) fn comment(&self, s: usize, e: usize, kind: &'static str) -> Comment {
        let text = &self.src.text[s..e];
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
            kind,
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

    pub(super) fn text(&self, n: Node) -> &str {
        self.src.text(n)
    }

    /// The token of a leaf: the literal of a keyword or operator, or the lexer rule of an
    /// identifier or literal.
    pub(super) fn t(&self, n: Node) -> J {
        let text = self.src.text(n);
        let kind: String = match n.kind() {
            "identifier" | "implicit_parameter" => ident_kind(text),
            "integer_literal" => "Integer_Literal".into(),
            "real_literal" => "Real_Literal".into(),
            "character_literal" => "Character_Literal".into(),
            "string_literal" | "verbatim_string_literal" => "String_Literal".into(),
            "raw_string_literal" => if text.starts_with('$') {
                "Interpolated_Raw_String"
            } else {
                "Raw_String_Literal"
            }
            .into(),
            _ => format!("'{text}'"),
        };
        J::T(self.src.tok(kind, n.start_byte(), n.end_byte()))
    }

    /// The `identifier` rule over a leaf.
    pub(super) fn ident(&self, n: Node) -> J {
        let text = self.src.text(n);
        let token = self.t(n);
        if text == "_" {
            r(self.src, "identifier", vec![r(self.src, "discard_token", vec![token])])
        } else if CONTEXTUAL.contains(&text) {
            r(self.src, "identifier", vec![r(self.src, "contextual_keyword", vec![token])])
        } else {
            r(self.src, "identifier", vec![token])
        }
    }

    /// One token per character of `n`, as the lexer splits `>>` and `>>=`.
    pub(super) fn split(&self, n: Node) -> Vec<J> {
        let (s, e) = (n.start_byte(), n.end_byte());
        let text = self.src.text(n);
        if text.ends_with(">=") {
            let mut out: Vec<J> = (s..e - 2).map(|i| self.tk("'>'", i, i + 1)).collect();
            out.push(self.tk("'>='", e - 2, e));
            out
        } else {
            (s..e).map(|i| self.tk("'>'", i, i + 1)).collect()
        }
    }
}

/// The token kind of an identifier: a contextual keyword, `_`, or `Simple_Identifier`.
pub(super) fn ident_kind(text: &str) -> String {
    if text == "_" || text == "__arglist" || CONTEXTUAL.contains(&text) {
        format!("'{text}'")
    } else {
        "Simple_Identifier".into()
    }
}
