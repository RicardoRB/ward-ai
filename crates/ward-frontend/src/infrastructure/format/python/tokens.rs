//! The tokens and rules of a source, read from the shaped tree.

use crate::infrastructure::python::PythonFrontend;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The text of a leaf is stored under this field; a rule has none.
const TEXT_FIELD: &str = "text";
const EOF_KIND: &str = "EOF";
/// The kind of a token that the parser invented to recover from an error.
const MISSING: &str = "<missing ";

/// One token of the lexer, with the positions ANTLR gives it.
#[derive(Debug, Clone)]
pub(super) struct TokenLeaf {
    pub(super) kind: String,
    pub(super) text: String,
    /// The index of the first character, in code points.
    pub(super) start: usize,
    /// The index after the last character, in code points.
    pub(super) end: usize,
    pub(super) line: usize,
    /// The 0-based column, in code points.
    pub(super) column: usize,
}

/// One rule of the parse tree.
#[derive(Debug, Clone)]
pub(super) struct RuleLeaf {
    pub(super) kind: String,
    pub(super) line: usize,
}

/// The tokens, without the end of file, and the rules of a source, both in tree order.
pub(super) struct Shape {
    pub(super) tokens: Vec<TokenLeaf>,
    pub(super) rules: Vec<RuleLeaf>,
}

/// Shapes `source`, or returns the line of its first syntax error.
pub(super) fn shape(source: &str) -> Result<Shape, usize> {
    let tree = PythonFrontend::shape_text(source).map_err(|(line, _)| line)?;
    let mut shape = Shape {
        tokens: Vec::new(),
        rules: Vec::new(),
    };
    let mut pending = vec![&tree];
    while let Some(node) = pending.pop() {
        if node.fields.contains_key(TEXT_FIELD) {
            push_token(&mut shape.tokens, node);
        } else {
            shape.rules.push(RuleLeaf {
                kind: node.kind.clone(),
                line: node.span.start_line(),
            });
            pending.extend(node.children.iter().rev());
        }
    }
    match missing_token_line(&shape.tokens) {
        Some(line) => Err(line),
        None => Ok(shape),
    }
}

/// The line where `Python3Parser` first had to conjure a token (`<missing INDENT>`): the frontend
/// keeps those tokens in the tree, and the parser reports the error at the token that follows.
fn missing_token_line(tokens: &[TokenLeaf]) -> Option<usize> {
    let first = tokens
        .iter()
        .position(|token| token.kind.starts_with(MISSING))?;
    let next = tokens[first..]
        .iter()
        .find(|token| !token.kind.starts_with(MISSING));
    Some(next.unwrap_or(&tokens[first]).line)
}

fn push_token(tokens: &mut Vec<TokenLeaf>, node: &SyntaxNode) {
    if node.kind == EOF_KIND {
        return;
    }
    tokens.push(TokenLeaf {
        kind: node.kind.clone(),
        text: node.fields.get(TEXT_FIELD).cloned().unwrap_or_default(),
        start: node.span.start_offset(),
        end: node.span.end_offset(),
        line: node.span.start_line(),
        column: node.span.start_column().saturating_sub(1),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_gives_its_tokens_without_the_end_of_file_and_its_rules() {
        let shape = shape("x = 1\n").unwrap();
        let kinds: Vec<&str> = shape.tokens.iter().map(|t| t.kind.as_str()).collect();
        assert_eq!(kinds, ["NAME", "'='", "NUMBER", "NEWLINE"]);
        assert_eq!(shape.rules[0].kind, "file_input");
        assert_eq!(shape.tokens[2].text, "1");
        assert_eq!((shape.tokens[2].start, shape.tokens[2].end), (4, 5));
        assert_eq!((shape.tokens[2].line, shape.tokens[2].column), (1, 4));
    }

    #[test]
    fn a_block_without_indent_is_an_error_at_the_next_token() {
        assert_eq!(shape("if True:\nprint(1)\n").err(), Some(2));
    }

    #[test]
    fn a_syntax_error_gives_its_line() {
        assert_eq!(shape("x = 1\ndef broken(:\n").err(), Some(2));
    }
}
