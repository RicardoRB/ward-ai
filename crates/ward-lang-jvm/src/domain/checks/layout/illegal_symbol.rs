//! A symbol of a configured set of Unicode code points in comments, literals or names.
use crate::domain::radix::HEX_RADIX;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::leaf_text;

/// Where a symbol is looked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    /// The text of a comment.
    Comment,
    /// A string literal.
    Text,
    /// A character literal.
    Char,
    /// A text block.
    TextBlock,
    /// A name.
    Identifier,
}

impl Token {
    /// The token a name of the rule option stands for.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "COMMENT_CONTENT" => Some(Self::Comment),
            "STRING_LITERAL" => Some(Self::Text),
            "CHAR_LITERAL" => Some(Self::Char),
            "TEXT_BLOCK_CONTENT" => Some(Self::TextBlock),
            "IDENT" => Some(Self::Identifier),
            _ => None,
        }
    }

    fn of_node(node: &SyntaxNode) -> Option<Self> {
        match node.kind.as_str() {
            "comment" => Some(Self::Comment),
            "STRING_LITERAL" => Some(Self::Text),
            "CHAR_LITERAL" => Some(Self::Char),
            "TEXT_BLOCK" => Some(Self::TextBlock),
            "IDENTIFIER" => Some(Self::Identifier),
            _ => None,
        }
    }
}

/// Code point ranges from a comma-separated list such as `0x2705, 0x1F600-0x1F64F`.
///
/// # Errors
/// Names the part that is not a hexadecimal code point or range.
pub fn code_ranges(list: &str) -> Result<Vec<(u32, u32)>, String> {
    let point = |part: &str| {
        let digits = part.trim().trim_start_matches("0x").trim_start_matches("0X");
        u32::from_str_radix(digits, HEX_RADIX).map_err(|_| part.trim().to_owned())
    };
    list.split(',')
        .filter(|part| !part.trim().is_empty())
        .map(|part| match part.split_once('-') {
            Some((from, to)) => Ok((point(from)?, point(to)?)),
            None => point(part).map(|p| (p, p)),
        })
        .collect()
}

fn span_of(node: &SyntaxNode, line: usize, column: usize, offset: usize) -> Span {
    Span::new(line, column, line, column + 1, offset, offset + 1).unwrap_or(node.span)
}

fn symbols_in(node: &SyntaxNode, written: &str, ranges: &[(u32, u32)]) -> Vec<Hit> {
    let (mut line, mut column, mut offset) = (node.span.start_line(), node.span.start_column(), node.span.start_offset());
    let mut hits = Vec::new();
    for c in written.chars() {
        if ranges.iter().any(|&(from, to)| (from..=to).contains(&u32::from(c))) {
            hits.push(Hit::with(span_of(node, line, column, offset), c.to_string()));
        }
        offset += 1;
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    hits
}

/// A code point of `ranges` in a token of the kinds in `tokens`.
pub fn illegal_symbol(ranges: Vec<(u32, u32)>, tokens: Vec<Token>) -> FindBoxed {
    Box::new(move |root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| Token::of_node(n).is_some_and(|t| tokens.contains(&t)))
            .flat_map(|n| {
                let written = if n.children.is_empty() { leaf_text(n) } else { "" };
                let written = if n.kind == "comment" { n.fields.get("text").map_or("", String::as_str) } else { written };
                symbols_in(n, written, &ranges)
            })
            .collect()
    })
}
