//! The Kotlin `LanguageFrontend`: lex, parse, place the comments, report a broken file once.

use super::lexer::{Lexeme, lex};
use super::parser::P;
use super::token::T;
use crate::infrastructure::java::node::{Comment, convert, place};
use crate::infrastructure::source::{Shaped, Src, Tok, counted};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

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
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("kotlinFile", Span::NOWHERE)))
    }

    /// The tree of `text`, or none when it has more than `max_nodes` nodes: a file with more
    /// tokens than that is not parsed, and the parse stops once the top-level declarations it has
    /// read hold more.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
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
        // Every token of the file is a node of its tree.
        if types.len() as u64 > max_nodes {
            return Ok((None, types.len() as u64));
        }
        let mut parser = P::new(types, tokens, max_nodes, counting);
        let tree = parser.kotlin_file();
        if parser.over() {
            return Ok((None, parser.read_nodes()));
        }
        let tree = tree.ok_or_else(|| parser.error_position())?;
        if counting {
            // The declarations were counted and dropped: what is left is the rest of the file.
            let rest = convert(&tree, &Src::new(text)).node_count();
            return Ok((None, parser.read_nodes() + rest + comments.len() as u64));
        }
        let tree = place(tree, &mut comments.into_iter(), &mut None);
        let read = parser.read_nodes();
        Ok((Some(convert(&tree, &Src::new(text))), read))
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
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), max_nodes, true), max_nodes)
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    const LIMIT: u64 = 100;

    fn dense() -> String {
        "val x = listOf(1, 2) // c\n".repeat(300)
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("Dense.kt", AnalysisLanguage::Kotlin, text).expect("unit")
    }

    #[test]
    fn the_parse_stops_reading_declarations_once_they_pass_the_limit() {
        let text = dense();
        let all = KotlinFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, read) = KotlinFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(read > LIMIT && read < all / 2, "the parse stopped after {read} of {all} nodes");
    }

    #[test]
    fn a_file_with_more_tokens_than_the_limit_is_not_parsed() {
        let (tree, read) = KotlinFrontend::shape_within(&dense(), 10, false).expect("shapes");
        assert!(tree.is_none());
        assert!(read > 10, "the token count {read} is the evidence");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_far_over_it_is_over() {
        let text = dense();
        let all = KotlinFrontend::shape_text(&text).expect("shapes").node_count();
        assert_eq!(KotlinFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(KotlinFrontend.count_nodes(&unit(&text), all / 2), NodeCount::Over);
    }
}
