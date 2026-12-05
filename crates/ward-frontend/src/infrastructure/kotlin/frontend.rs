//! The Kotlin `LanguageFrontend`: lex, parse, place the comments, report a broken file once.

use super::lexer::{Lexeme, lex};
use super::parser::P;
use super::token::T;
use crate::infrastructure::antlr_tree::{Comment, convert, place};
use crate::infrastructure::source::{Src, Tok};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};

/// The rule id of every syntax finding.
const SYNTAX_RULE_ID: &str = "syntax";

/// The message of the one finding a file with syntax errors gets.
const SYNTAX_MESSAGE: &str = "syntax error";

/// Parses Kotlin into the `KotlinParser.g4` tree.
///
/// A file the lexer or the parser rejects gets one syntax finding and an empty tree, so no rule
/// runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct KotlinFrontend;

impl KotlinFrontend {
    /// The tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the character or token that does not parse.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        let lexemes = lex(&chars)?;
        let (types, tokens): (Vec<T>, Vec<Tok>) = lexemes
            .iter()
            .filter(|l| !l.hidden)
            .map(|l| (l.t, tok(l)))
            .unzip();
        let comments: Vec<Comment> = lexemes
            .iter()
            .filter(|l| l.hidden)
            .map(|l| comment(l, &chars))
            .collect();
        let mut parser = P::new(types, tokens);
        let tree = parser
            .kotlin_file()
            .ok_or_else(|| parser.error_position())?;
        let tree = place(tree, &mut comments.into_iter(), &mut None);
        Ok(convert(&tree, &Src::new(text)))
    }
}

fn index(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

pub(super) fn tok(l: &Lexeme) -> Tok {
    Tok {
        kind: l.t.name().to_string(),
        line: l.line,
        col: l.col,
        start: index(l.start),
        stop: index(l.start + l.len) - 1,
        eof: l.t == T::Eof,
    }
}

/// A comment and its span, as `SyntaxSpans.comment` computes it from UTF-16 lengths.
fn comment(l: &Lexeme, chars: &[char]) -> Comment {
    let text: String = chars[l.start..l.start + l.len].iter().collect();
    let units = text.encode_utf16().count();
    let newlines = text.matches('\n').count();
    let end_column = if newlines == 0 {
        l.col + units
    } else {
        let last = text
            .rfind('\n')
            .map_or(0, |i| text[..i].encode_utf16().count());
        (units - last - 1).max(1)
    };
    let span = Span::new(
        l.line,
        l.col + 1,
        l.line + newlines,
        end_column,
        l.start,
        l.start + l.len,
    )
    .unwrap_or(Span::NOWHERE);
    Comment {
        start: index(l.start),
        span,
        text,
    }
}

impl LanguageFrontend for KotlinFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        match Self::shape_text(unit.text()) {
            Ok(tree) => ParseResult {
                tree,
                diagnostics: Vec::new(),
            },
            Err((line, column)) => ParseResult {
                tree: SyntaxNode::leaf("kotlinFile", Span::NOWHERE),
                diagnostics: syntax_finding(unit.path(), line, column)
                    .into_iter()
                    .collect(),
            },
        }
    }
}

fn syntax_finding(path: &str, line: usize, column: usize) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: SYNTAX_RULE_ID.to_string(),
        severity: AnalysisSeverity::Error,
        message: SYNTAX_MESSAGE.to_string(),
    };
    AnalysisFinding::new(detail, Some(path.to_string()), Some((line, column))).ok()
}
