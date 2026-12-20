//! Reads the XML of an Android manifest or resource file into a [`SyntaxNode`] tree with exact
//! positions. It reads elements, attributes, text, CDATA, comments, processing instructions and the
//! five predefined and the numeric character references. It rejects a DOCTYPE, so no entity is ever
//! expanded or fetched, and it never fails: a problem is a diagnostic next to an empty document.

mod entities;
mod positions;
mod reader;

use crate::domain::syntax;
use positions::Positions;
use reader::Reader;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A syntax problem of an XML text, with its 1-based position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlDiagnostic {
    /// What is wrong.
    pub message: String,
    /// The line of the problem.
    pub line: usize,
    /// The column of the problem.
    pub column: usize,
}

/// What [`parse`] reads from a text: the tree, which is an empty document when the text is not
/// well formed, and the problem found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlResult {
    /// The root node.
    pub tree: SyntaxNode,
    /// At most one problem; empty when the text is well formed.
    pub diagnostics: Vec<XmlDiagnostic>,
}

/// A problem in the text, at a code point offset; [`parse`] turns it into a diagnostic.
#[derive(Debug)]
pub struct XmlError {
    message: String,
    offset: usize,
}

impl XmlError {
    pub fn new(message: impl Into<String>, offset: usize) -> Self {
        Self {
            message: message.into(),
            offset,
        }
    }
}

/// Reads an XML text.
#[must_use]
pub fn parse(text: &str) -> XmlResult {
    let chars: Vec<char> = text.chars().collect();
    let positions = Positions::new(&chars);
    match Reader::new(&chars, &positions).document() {
        Ok(tree) => XmlResult {
            tree,
            diagnostics: Vec::new(),
        },
        Err(problem) => {
            let offset = problem.offset.min(chars.len());
            XmlResult {
                tree: SyntaxNode {
                    kind: syntax::DOCUMENT.to_owned(),
                    span: positions.span(0, 0),
                    fields: ward_analysis_api::domain::ir::Fields::default(),
                    children: Vec::new().into(),
                },
                diagnostics: vec![XmlDiagnostic {
                    message: problem.message,
                    line: positions.line(offset),
                    column: positions.column(offset),
                }],
            }
        }
    }
}
