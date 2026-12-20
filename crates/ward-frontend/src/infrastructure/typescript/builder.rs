//! The builder: tokens, the names the lexers give them, and the helpers every part shares.

use super::node::{Comment, J, r};
use crate::infrastructure::source::{Src, Tok};
use std::cell::RefCell;
use std::collections::HashSet;
use tree_sitter::Node;
use ward_analysis_api::domain::ir::Span;

/// The words `TypeScriptLexer.g4` reads as keyword tokens, whose display name is the quoted text.
const TS_KEYWORDS: &[&str] = &[
    "break",
    "do",
    "instanceof",
    "typeof",
    "case",
    "else",
    "new",
    "var",
    "catch",
    "finally",
    "return",
    "void",
    "continue",
    "for",
    "switch",
    "while",
    "debugger",
    "function",
    "this",
    "with",
    "default",
    "if",
    "throw",
    "delete",
    "in",
    "try",
    "as",
    "satisfies",
    "accessor",
    "override",
    "get",
    "set",
    "using",
    "asserts",
    "infer",
    "out",
    "global",
    "from",
    "readonly",
    "async",
    "await",
    "yield",
    "class",
    "enum",
    "extends",
    "super",
    "const",
    "export",
    "import",
    "implements",
    "let",
    "private",
    "public",
    "interface",
    "package",
    "protected",
    "static",
    "any",
    "number",
    "never",
    "boolean",
    "string",
    "unique",
    "symbol",
    "undefined",
    "object",
    "of",
    "keyof",
    "type",
    "constructor",
    "namespace",
    "require",
    "module",
    "declare",
    "abstract",
    "is",
    "null",
];

/// The words `JavaScriptLexer.g4` reads as keyword tokens.
/// The JavaScript words that only strict code makes keywords; `let` and `static` have rules of
/// their own.
const STRICT_ONLY: &[&str] = &[
    "implements",
    "private",
    "public",
    "protected",
    "interface",
    "package",
];

const JS_KEYWORDS: &[&str] = &[
    "break",
    "do",
    "instanceof",
    "typeof",
    "case",
    "else",
    "new",
    "var",
    "catch",
    "finally",
    "return",
    "void",
    "continue",
    "for",
    "switch",
    "while",
    "debugger",
    "function",
    "this",
    "with",
    "default",
    "if",
    "throw",
    "delete",
    "in",
    "try",
    "as",
    "from",
    "of",
    "async",
    "await",
    "yield",
    "class",
    "enum",
    "extends",
    "super",
    "const",
    "export",
    "import",
    "implements",
    "private",
    "public",
    "interface",
    "package",
    "protected",
    "static",
    "null",
];

/// The grammar a unit is shaped into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Dialect {
    TypeScript,
    JavaScript,
}

pub(super) struct B<'s, 'a> {
    pub(super) src: &'s Src<'a>,
    /// Start and end bytes of every token, in order, for the start token of an empty rule.
    pub(super) leaves: Vec<(usize, usize)>,
    pub(super) dialect: Dialect,
    /// Byte offsets of the `;` tokens that a nested `eos` already took.
    pub(super) consumed: RefCell<HashSet<usize>>,
    /// Byte offsets of the `let` and `static` words that the JavaScript lexer reads in strict
    /// mode, as `StrictLet` and `Static`.
    pub(super) strict_words: HashSet<usize>,
}

/// The children of a node, without comments.
pub(super) fn ch(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor)
        .filter(|c| c.kind() != "comment" && c.kind() != "html_comment")
        .collect()
}

/// The named children of a node, without comments.
pub(super) fn named(n: Node) -> Vec<Node> {
    ch(n).into_iter().filter(Node::is_named).collect()
}

/// The child in field `name`.
pub(super) fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}

/// The display name of a numeric literal of either lexer.
pub(super) fn number_kind(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    let big = lower.ends_with('n') && !lower.starts_with("0x")
        || lower.starts_with("0x") && lower.ends_with('n');
    let body = if big {
        &lower[..lower.len() - 1]
    } else {
        lower.as_str()
    };
    let kind = if body.starts_with("0x") {
        ("HexIntegerLiteral", "BigHexIntegerLiteral")
    } else if body.starts_with("0o") {
        ("OctalIntegerLiteral2", "BigOctalIntegerLiteral")
    } else if body.starts_with("0b") {
        ("BinaryIntegerLiteral", "BigBinaryIntegerLiteral")
    } else if body.len() > 1 && body.starts_with('0') && body.bytes().all(|b| b.is_ascii_digit()) {
        ("OctalIntegerLiteral", "BigDecimalIntegerLiteral")
    } else {
        ("DecimalLiteral", "BigDecimalIntegerLiteral")
    };
    if big { kind.1 } else { kind.0 }
}

// Words, keywords and comments.
impl B<'_, '_> {
    pub(super) fn ts(&self) -> bool {
        self.dialect == Dialect::TypeScript
    }

    /// Whether the lexer of the dialect reads `text` as a keyword token.
    pub(super) fn is_keyword(&self, text: &str) -> bool {
        match self.dialect {
            Dialect::TypeScript => TS_KEYWORDS.contains(&text),
            Dialect::JavaScript => JS_KEYWORDS.contains(&text) || text == "let" || text == "yield*",
        }
    }

    /// Whether the JavaScript lexer reads the word `text` at byte `s` as an `Identifier`, though it
    /// is a keyword in strict code: outside a `'use strict'` scope.
    pub(super) fn sloppy_word(&self, text: &str, s: usize) -> bool {
        self.dialect == Dialect::JavaScript
            && STRICT_ONLY.contains(&text)
            && !self.strict_words.contains(&s)
    }

    /// The display name of the word `text` at byte `s`.
    pub(super) fn word_kind_at(&self, text: &str, s: usize) -> String {
        if self.sloppy_word(text, s) {
            "Identifier".into()
        } else {
            self.word_kind(text)
        }
    }

    /// The display name of a word: its quoted text for a keyword, else `Identifier`.
    pub(super) fn word_kind(&self, text: &str) -> String {
        if self.dialect == Dialect::JavaScript && text == "let" {
            return "NonStrictLet".into();
        }
        if text == "true" || text == "false" {
            return "BooleanLiteral".into();
        }
        if self.is_keyword(text) {
            format!("'{text}'")
        } else {
            "Identifier".into()
        }
    }

    /// A comment between `s` and `e`, with the span `SyntaxSpans.comment` gives it.
    pub(super) fn comment(&self, s: usize, e: usize) -> Comment {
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
        }
    }

    pub(super) fn eof_tok(&self) -> Tok {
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
}

// Tokens, identifiers and operators.
impl B<'_, '_> {
    /// An empty rule whose start token is the first token at or after `byte`.
    pub(super) fn empty(&self, kind: &'static str, byte: usize) -> J {
        let i = self.leaves.partition_point(|&(s, _)| s < byte);
        let tok = match self.leaves.get(i) {
            Some(&(s, e)) => self.src.tok("", s, e),
            None => self.eof_tok(),
        };
        J::E(kind, tok)
    }

    pub(super) fn tk(&self, kind: &str, s: usize, e: usize) -> J {
        J::T(self.src.tok(kind, s, e))
    }

    /// A punctuation or keyword token, named by its quoted text.
    pub(super) fn lit(&self, n: Node) -> J {
        let text = self.src.text(n);
        self.tk(&format!("'{text}'"), n.start_byte(), n.end_byte())
    }

    /// The token of a leaf, named as the lexer names it.
    pub(super) fn t(&self, n: Node) -> J {
        let text = self.src.text(n);
        let kind: String = match n.kind() {
            "identifier"
            | "property_identifier"
            | "type_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "statement_identifier"
            | "predefined_type"
            | "this_type" => self.word_kind(text),
            "number" => number_kind(text).into(),
            "string" => "StringLiteral".into(),
            "regex" => "RegularExpressionLiteral".into(),
            "true" | "false" => "BooleanLiteral".into(),
            _ if n.is_named()
                && text
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$') =>
            {
                self.word_kind(text)
            }
            _ => {
                if text.chars().next().is_some_and(|c| c.is_alphabetic()) {
                    self.word_kind_at(text, n.start_byte())
                } else {
                    format!("'{text}'")
                }
            }
        };
        J::T(self.src.tok(kind, n.start_byte(), n.end_byte()))
    }

    /// The token of a word at bytes `s..e`.
    pub(super) fn word(&self, s: usize, e: usize) -> J {
        let kind = self.word_kind_at(&self.src.text[s..e], s);
        self.tk(&kind, s, e)
    }

    /// `identifier`: a name, or a contextual keyword the rule lists.
    pub(super) fn identifier(&self, n: Node) -> J {
        r(self.src, "identifier", vec![self.t(n)])
    }

    /// `identifierName`: an `identifier` or a reserved word.
    pub(super) fn identifier_name(&self, n: Node) -> J {
        self.identifier_name_at(n.start_byte(), n.end_byte())
    }

    pub(super) fn identifier_name_at(&self, s: usize, e: usize) -> J {
        let text = &self.src.text[s..e];
        // The JavaScript lexer reads `static` as a keyword only in strict code.
        let sloppy_static =
            self.dialect == Dialect::JavaScript && text == "static" && !self.strict_words.contains(&s);
        let tok = if sloppy_static { self.tk("Identifier", s, e) } else { self.word(s, e) };
        if text == "null" || text == "true" || text == "false" {
            r(self.src, "identifierName", vec![r(self.src, "reservedWord", vec![tok])])
        } else if self.in_identifier(text) || self.sloppy_word(text, s) || sloppy_static {
            r(self.src, "identifierName", vec![r(self.src, "identifier", vec![tok])])
        } else {
            r(self.src,
                "identifierName",
                vec![r(self.src, "reservedWord", vec![r(self.src, "keyword", vec![tok])])],
            )
        }
    }

    /// Whether rule `identifier` of the dialect accepts the word `text`.
    pub(super) fn in_identifier(&self, text: &str) -> bool {
        const TS_IDENT: &[&str] = &[
            "async",
            "as",
            "is",
            "satisfies",
            "accessor",
            "override",
            "get",
            "set",
            "using",
            "asserts",
            "infer",
            "out",
            "global",
            "from",
            "yield",
            "of",
            "any",
            "number",
            "boolean",
            "string",
            "unique",
            "symbol",
            "never",
            "undefined",
            "object",
            "keyof",
            "type",
            "constructor",
            "namespace",
            "abstract",
            "declare",
        ];
        const JS_IDENT: &[&str] = &["async", "as", "from", "yield", "of", "let"];
        let list = match self.dialect {
            Dialect::TypeScript => TS_IDENT,
            Dialect::JavaScript => JS_IDENT,
        };
        !self.is_keyword(text) || list.contains(&text)
    }

    /// The tokens of an operator that the lexer splits: TypeScript has no `>>` or `>>>` token.
    pub(super) fn op_tokens(&self, n: Node) -> Vec<J> {
        let (s, e) = (n.start_byte(), n.end_byte());
        let text = self.src.text(n);
        if self.ts() && (text == ">>" || text == ">>>") {
            (s..e).map(|i| self.tk("'>'", i, i + 1)).collect()
        } else {
            vec![self.lit(n)]
        }
    }
}
