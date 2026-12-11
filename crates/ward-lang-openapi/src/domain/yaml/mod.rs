//! Reads YAML and JSON into the syntax tree of [`syntax`], with the position of every key, value
//! and item.

mod anchors;
mod block;
mod block_scalar;
mod cursor;
mod entries;
mod flow;
mod keys;
mod leaves;
mod nodes;
mod parser;
mod plain;
mod scalars;
mod source;

use parser::Parser;
use source::Source;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The node kinds and field names of the syntax tree that [`parse`] builds for YAML and JSON.
pub mod syntax {
    /// A mapping; its children are entries in file order.
    pub const OBJECT: &str = "object";
    /// One key and its value: the children are the key node and the value node.
    pub const ENTRY: &str = "entry";
    /// The key of an entry; always text, even when written as a number.
    pub const KEY: &str = "key";
    /// A sequence; its children are the items.
    pub const ARRAY: &str = "array";
    /// A text scalar.
    pub const STRING: &str = "string";
    /// A numeric scalar; the value is the text as written.
    pub const NUMBER: &str = "number";
    /// A boolean scalar.
    pub const BOOLEAN: &str = "boolean";
    /// A null scalar.
    pub const NULL: &str = "null";
    /// The root of a text that could not be read.
    pub const DOCUMENT: &str = "document";
    /// The field with the text of a scalar or key.
    pub const VALUE: &str = "value";
    /// The field of a key written without quotes that YAML reads as a number.
    pub const NUMERIC: &str = "numeric";
    /// The field of an expanded alias with the name of the anchor.
    pub const ALIAS: &str = "alias";
    /// The field of an expanded alias with the `line:column` of the anchored original.
    pub const ORIGIN: &str = "origin";
}

/// A problem found while reading a YAML or JSON document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YamlDiagnostic {
    /// What is wrong.
    pub message: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column.
    pub column: usize,
}

/// The tree and the diagnostics of one text; a text with a diagnostic has an empty `document` tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YamlResult {
    /// The root of the document.
    pub tree: SyntaxNode,
    /// The problems; empty when the text was read completely.
    pub diagnostics: Vec<YamlDiagnostic>,
}

impl YamlResult {
    /// Whether the text was read without a problem.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Reads one YAML or JSON document.
///
/// JSON is YAML, so one parser reads both and the file extension never decides the format. It
/// never panics for a text: a problem is a diagnostic, and the tree is then an empty document.
#[must_use]
pub fn parse(text: &str) -> YamlResult {
    let source = Source::new(text);
    if let Some(binary) = source.chars.iter().position(|c| *c == '\0') {
        return failure(&source, "the file is binary, not text", binary);
    }
    let mut parser = Parser::new(source);
    match parser.document() {
        Ok(tree) => YamlResult {
            tree,
            diagnostics: Vec::new(),
        },
        Err(fail) => failure(&parser.src, &fail.message, fail.offset),
    }
}

/// The result of a text with a problem at `offset`: an empty document and a diagnostic.
fn failure(source: &Source, message: &str, offset: usize) -> YamlResult {
    let at = offset.min(source.chars.len());
    let tree = SyntaxNode {
        kind: syntax::DOCUMENT.to_owned(),
        span: source.span(source.start, source.start),
        fields: ward_analysis_api::domain::ir::Fields::default(),
        children: Vec::new(),
    };
    let problem = YamlDiagnostic {
        message: message.to_owned(),
        line: source.line(at),
        column: source.column(at),
    };
    YamlResult {
        tree,
        diagnostics: vec![problem],
    }
}
