//! The tokens that duplicate detection compares: the leaves of a syntax tree in source order.
//! Comments, layout newlines and error nodes are left out, as copy detectors do.
//!
//! shortcut: only the Java, Python, Kotlin, TypeScript and JavaScript grammars name their literal,
//! identifier and annotation kinds here; the other languages compare exact text until their slice
//! adds a vocabulary.

use super::options::DuplicateCodeOptions;
use std::collections::{BTreeMap, HashMap};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Span, SyntaxNode};

const LITERAL: &str = "<literal>";
const IDENTIFIER: &str = "<identifier>";
const SEPARATOR: char = '\u{0}';
const TEXT: &str = "text";
const SKIPPED: [&str; 3] = ["comment", "error", "NL"];

/// A token: the value two tokens are compared by, and where it sits in its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// What two tokens are compared by.
    pub value: String,
    /// The place of the token.
    pub span: Span,
}

/// The tokens of one file with their values replaced by the ids an [`Interner`] gave them, so that a
/// project's tokens cost a few bytes each instead of a string each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileTokens {
    pub(super) ids: Vec<u32>,
    pub(super) spans: Vec<Span>,
}

impl FileTokens {
    /// The number of tokens.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether the file has no token.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

/// Gives equal token values the same id, across every file it is used for.
#[derive(Debug, Default)]
pub struct Interner {
    ids: HashMap<String, u32>,
}

impl Interner {
    /// `tokens` as ids and spans.
    pub fn file(&mut self, tokens: &[Token]) -> FileTokens {
        FileTokens {
            ids: tokens.iter().map(|token| self.id(&token.value)).collect(),
            spans: tokens.iter().map(|token| token.span).collect(),
        }
    }

    /// The tokens of a file that names each of its distinct values once: `values`, and for each
    /// token the place of its value among them and its span. A value is looked up once, however
    /// many tokens have it. None when a place is outside `values`.
    #[must_use]
    pub fn table(&mut self, values: &[&str], tokens: &[(usize, Span)]) -> Option<FileTokens> {
        let ids: Vec<u32> = values.iter().map(|value| self.id(value)).collect();
        Some(FileTokens {
            ids: tokens.iter().map(|(place, _)| ids.get(*place).copied()).collect::<Option<_>>()?,
            spans: tokens.iter().map(|(_, span)| *span).collect(),
        })
    }

    fn id(&mut self, value: &str) -> u32 {
        if let Some(id) = self.ids.get(value) {
            return *id;
        }
        let id = u32::try_from(self.ids.len()).unwrap_or(u32::MAX);
        self.ids.insert(value.to_owned(), id);
        id
    }
}

/// The tokens of every file of `files` as ids, under one [`Interner`].
#[must_use]
pub fn compact(files: &BTreeMap<String, Vec<Token>>) -> BTreeMap<String, FileTokens> {
    let mut interner = Interner::default();
    files
        .iter()
        .map(|(path, tokens)| (path.clone(), interner.file(tokens)))
        .collect()
}

struct Vocabulary {
    literals: &'static [&'static str],
    identifiers: &'static [&'static str],
    annotations: &'static [&'static str],
    /// Nodes that are left out whatever the options: lines that many files share by design.
    headers: &'static [&'static str],
}

const fn vocabulary(language: AnalysisLanguage) -> Vocabulary {
    match language {
        AnalysisLanguage::Python => Vocabulary {
            literals: &["STRING", "NUMBER"],
            identifiers: &["NAME"],
            annotations: &["decorator"],
            headers: &[],
        },
        AnalysisLanguage::Kotlin => Vocabulary {
            literals: &[
                "RealLiteral",
                "FloatLiteral",
                "DoubleLiteral",
                "LongLiteral",
                "IntegerLiteral",
                "HexLiteral",
                "BinLiteral",
                "BooleanLiteral",
                "NullLiteral",
                "CharacterLiteral",
                "LineStrText",
                "MultiLineStrText",
            ],
            identifiers: &["Identifier"],
            annotations: &["annotation", "fileAnnotation", "annotations"],
            headers: &["packageHeader", "importList"],
        },
        AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript => Vocabulary {
            literals: &[
                "NullLiteral",
                "BooleanLiteral",
                "DecimalLiteral",
                "HexIntegerLiteral",
                "OctalIntegerLiteral",
                "BinaryIntegerLiteral",
                "BigHexIntegerLiteral",
                "BigOctalIntegerLiteral",
                "BigBinaryIntegerLiteral",
                "BigDecimalIntegerLiteral",
                "RegularExpressionLiteral",
                "StringLiteral",
            ],
            identifiers: &["Identifier"],
            annotations: &["decorator", "decoratorList"],
            headers: &[],
        },
        AnalysisLanguage::Java => Vocabulary {
            literals: &[
                "DECIMAL_LITERAL",
                "HEX_LITERAL",
                "OCT_LITERAL",
                "BINARY_LITERAL",
                "FLOAT_LITERAL",
                "HEX_FLOAT_LITERAL",
                "BOOL_LITERAL",
                "CHAR_LITERAL",
                "STRING_LITERAL",
                "TEXT_BLOCK",
                "NULL_LITERAL",
            ],
            identifiers: &["IDENTIFIER"],
            annotations: &["annotation"],
            // Package and import lines repeat across files and are not copied code.
            headers: &["packageDeclaration", "importDeclaration"],
        },
        _ => Vocabulary {
            literals: &[],
            identifiers: &[],
            annotations: &[],
            headers: &[],
        },
    }
}

/// The tokens of `root`, a tree of `language`, in source order.
#[must_use]
pub fn tokens_of(
    root: &SyntaxNode,
    language: AnalysisLanguage,
    options: &DuplicateCodeOptions,
) -> Vec<Token> {
    let mut tokens = Vec::new();
    collect(root, &vocabulary(language), options, &mut tokens);
    tokens
}

fn collect(
    node: &SyntaxNode,
    vocabulary: &Vocabulary,
    options: &DuplicateCodeOptions,
    tokens: &mut Vec<Token>,
) {
    if skipped(node, vocabulary, options) {
        return;
    }
    if node.children.is_empty() {
        if let Some(text) = node.fields.get(TEXT) {
            tokens.push(Token {
                value: value(&node.kind, text, vocabulary, options),
                span: node.span,
            });
        }
    } else {
        for child in &node.children {
            collect(child, vocabulary, options, tokens);
        }
    }
}

fn skipped(node: &SyntaxNode, vocabulary: &Vocabulary, options: &DuplicateCodeOptions) -> bool {
    SKIPPED.contains(&node.kind.as_str())
        || vocabulary.headers.contains(&node.kind.as_str())
        || (options.ignore_annotations && vocabulary.annotations.contains(&node.kind.as_str()))
}

fn value(
    kind: &str,
    text: &str,
    vocabulary: &Vocabulary,
    options: &DuplicateCodeOptions,
) -> String {
    if options.ignore_literals && vocabulary.literals.contains(&kind) {
        return LITERAL.to_owned();
    }
    if options.ignore_identifiers && vocabulary.identifiers.contains(&kind) {
        return IDENTIFIER.to_owned();
    }
    // Layout tokens such as Python's NEWLINE carry the next line's indentation as their text.
    if text.trim().is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}{SEPARATOR}{text}")
    }
}
