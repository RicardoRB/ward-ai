//! The names a macro invocation reads: its identifiers that are not after `.`, `::` or `$`, and
//! the names inside the `{..}` fields of its string literals.
use super::walk::Walk;
use crate::domain::trees::name;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::ReferenceAccess;

const IDENTIFIERS: [&str; 3] = ["NON_KEYWORD_IDENTIFIER", "RAW_IDENTIFIER", "'self'"];
/// The words the lexer reads as keywords that are names too: `union` and `macro_rules` are keywords
/// only where an item starts, and `dyn`, `async`, `await` and `try` only from the 2018 edition on.
const CONTEXTUAL: [&str; 6] = ["'union'", "'macro_rules'", "'dyn'", "'async'", "'await'", "'try'"];
const STRINGS: [&str; 2] = ["STRING_LITERAL", "RAW_STRING_LITERAL"];
const NOT_A_NAME: [&str; 3] = [".", "::", "$"];

fn leaves<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        out.push(node);
    }
    node.children.iter().for_each(|c| leaves(c, out));
}

/// A contextual keyword is a name unless it starts an item: `macro_rules!` or `union Name`.
fn contextual_name(leaf: &SyntaxNode, next: Option<&&SyntaxNode>) -> bool {
    let item_start = next.is_some_and(|n| {
        let text = leaf_text(n);
        text == "!" || (leaf.kind == "'union'" && IDENTIFIERS.contains(&n.kind.as_str()) && text != "self")
    });
    CONTEXTUAL.contains(&leaf.kind.as_str()) && !item_start
}

fn leaf_text(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

impl Walk {
    pub(super) fn invocation(&mut self, node: &SyntaxNode) {
        let mut found = Vec::new();
        node.children
            .iter()
            .filter(|c| c.kind != "simplePath")
            .for_each(|c| leaves(c, &mut found));
        for (index, leaf) in found.iter().enumerate() {
            let named = (IDENTIFIERS.contains(&leaf.kind.as_str())
                || contextual_name(leaf, found.get(index + 1)))
                && (index == 0 || !NOT_A_NAME.contains(&leaf_text(found[index - 1])));
            if named {
                self.builder
                    .reference(&name(leaf), leaf.span, ReferenceAccess::Read);
            } else if STRINGS.contains(&leaf.kind.as_str()) {
                self.format_names(leaf);
            }
        }
    }

    /// Reads the names a format string spells in its `{name}` fields and `name$` arguments.
    fn format_names(&mut self, literal: &SyntaxNode) {
        let text: Vec<char> = leaf_text(literal).chars().collect();
        let mut index = 0;
        while index < text.len() {
            if text[index] != '{' {
                index += 1;
            } else if text.get(index + 1) == Some(&'{') {
                index += 2;
            } else {
                index = self.format_field(literal, &text, index + 1);
            }
        }
    }

    fn format_field(&mut self, literal: &SyntaxNode, text: &[char], start: usize) -> usize {
        let end = identifier_end(text, start);
        if end > start {
            self.format_record(literal, text, start, end);
        }
        let close = text[end.min(text.len())..]
            .iter()
            .position(|c| *c == '}')
            .map(|at| at + end);
        if let Some(close) = close
            && close > end
            && text[end] == ':'
        {
            let mut index = end;
            while index < close {
                let name_end = identifier_end(text, index);
                if name_end > index
                    && name_end < close
                    && text[name_end] == '$'
                    && !is_identifier_part(text[index - 1], false)
                {
                    self.format_record(literal, text, index, name_end);
                }
                index = name_end.max(index + 1);
            }
        }
        end.max(start)
    }

    fn format_record(&mut self, literal: &SyntaxNode, text: &[char], from: usize, to: usize) {
        let name: String = text[from..to].iter().collect();
        let span = inside(literal.span, text, from, to);
        self.builder.reference(&name, span, ReferenceAccess::Read);
    }
}

fn identifier_end(text: &[char], start: usize) -> usize {
    let mut end = start;
    while end < text.len() && is_identifier_part(text[end], end == start) {
        end += 1;
    }
    end
}

fn is_identifier_part(c: char, first: bool) -> bool {
    c == '_' || if first { c.is_alphabetic() } else { c.is_alphanumeric() }
}

/// The span of the characters `from..to` of the literal at `literal`, whose text is `text`.
pub(crate) fn inside(literal: Span, text: &[char], from: usize, to: usize) -> Span {
    let lines = text[..from].iter().filter(|c| **c == '\n').count();
    let column = match text[..from].iter().rposition(|c| *c == '\n') {
        None => literal.start_column() + from,
        Some(line_start) => from - line_start,
    };
    let line = literal.start_line() + lines;
    Span::new(
        line,
        column,
        line,
        column + (to - from),
        literal.start_offset() + from,
        literal.start_offset() + to,
    )
    .unwrap_or(literal)
}
