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
/// The value of a token that stands for text left out. It is equal to no token, so no run passes it.
const GAP: &str = "<gap>";
/// A test tool writes the string arguments of the calls whose name ends in this, and rewrites them.
const INLINE_SNAPSHOT: &str = "InlineSnapshot";
const ARGUMENTS: &str = "arguments";
const TYPE_ARGUMENTS: &str = "typeArguments";
const WRITTEN_TEXT: [&str; 2] = ["StringLiteral", "templateStringLiteral"];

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
    /// How many tokens stood for text left out: each has an id of its own, from the last one down.
    gaps: u32,
}

impl Interner {
    /// `tokens` as ids and spans.
    pub fn file(&mut self, tokens: &[Token]) -> FileTokens {
        FileTokens {
            ids: tokens.iter().map(|token| if token.value == GAP { self.gap() } else { self.id(&token.value) }).collect(),
            spans: tokens.iter().map(|token| token.span).collect(),
        }
    }

    /// The tokens of a file that names each of its distinct values once: `values`, and for each
    /// token the place of its value among them and its span. A value is looked up once, however
    /// many tokens have it. None when a place is outside `values`.
    #[must_use]
    pub fn table(&mut self, values: &[&str], tokens: &[(usize, Span)]) -> Option<FileTokens> {
        let ids: Vec<Option<u32>> = values.iter().map(|value| (*value != GAP).then(|| self.id(value))).collect();
        Some(FileTokens {
            ids: tokens.iter().map(|(place, _)| ids.get(*place).map(|id| id.unwrap_or_else(|| self.gap()))).collect::<Option<_>>()?,
            spans: tokens.iter().map(|(_, span)| *span).collect(),
        })
    }

    fn gap(&mut self) -> u32 {
        self.gaps += 1;
        u32::MAX - self.gaps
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
    /// Whether the language has test tools that write inline snapshots into the code.
    inline_snapshots: bool,
}

const fn vocabulary(language: AnalysisLanguage) -> Vocabulary {
    match language {
        AnalysisLanguage::Python => Vocabulary {
            literals: &["STRING", "NUMBER"],
            identifiers: &["NAME"],
            annotations: &["decorator"],
            headers: &[],
            inline_snapshots: false,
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
            inline_snapshots: false,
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
            inline_snapshots: true,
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
            inline_snapshots: false,
        },
        _ => Vocabulary {
            literals: &[],
            identifiers: &[],
            annotations: &[],
            headers: &[],
            inline_snapshots: false,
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
        let snapshot = vocabulary.inline_snapshots && calls_an_inline_snapshot(node);
        for child in &node.children {
            if snapshot && child.kind == ARGUMENTS {
                collect_snapshot_arguments(child, vocabulary, options, tokens);
            } else {
                collect(child, vocabulary, options, tokens);
            }
        }
    }
}

/// Whether `node` is a call whose method name ends in [`INLINE_SNAPSHOT`].
fn calls_an_inline_snapshot(node: &SyntaxNode) -> bool {
    node.children
        .iter()
        .position(|child| child.kind == ARGUMENTS)
        .and_then(|arguments| last_name(&node.children[..arguments]))
        .is_some_and(|name| name.ends_with(INLINE_SNAPSHOT))
}

/// The text of the last token of `nodes`, type arguments left out: the name a callee ends in.
fn last_name(nodes: &[SyntaxNode]) -> Option<&str> {
    let last = nodes.iter().rev().find(|node| node.kind != TYPE_ARGUMENTS)?;
    if last.children.is_empty() {
        return last.fields.get(TEXT).map(String::as_str);
    }
    last_name(&last.children)
}

/// Like [`collect`] for the arguments of such a call, each written text left out as a gap.
fn collect_snapshot_arguments(
    node: &SyntaxNode,
    vocabulary: &Vocabulary,
    options: &DuplicateCodeOptions,
    tokens: &mut Vec<Token>,
) {
    if node.kind == "argument" && is_written_text(node) {
        tokens.push(Token { value: GAP.to_owned(), span: node.span });
    } else if node.kind == ARGUMENTS || node.kind == "argumentList" {
        for child in &node.children {
            collect_snapshot_arguments(child, vocabulary, options, tokens);
        }
    } else {
        collect(node, vocabulary, options, tokens);
    }
}

/// Whether `node` is nothing but a string or a template.
fn is_written_text(node: &SyntaxNode) -> bool {
    WRITTEN_TEXT.contains(&node.kind.as_str()) || matches!(node.children.as_slice(), [only] if is_written_text(only))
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
