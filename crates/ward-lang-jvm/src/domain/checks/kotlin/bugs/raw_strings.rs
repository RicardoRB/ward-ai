//! A raw string whose indentation contradicts itself.
use super::{POSTFIX, nodes};
use crate::domain::checks::finder_checks::Hit;
use crate::domain::checks::kotlin::source_tokens::expression;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// `"""..."""` trimmed with `trimIndent()` whose content lines mix tabs and spaces to indent, or
/// whose closing quotes sit on their own line further right than a content line.
pub fn raw_string_indentation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    nodes(root, POSTFIX)
        .into_iter()
        .filter_map(|post| {
            let [literal, operation] = post.children.as_slice() else { return None };
            let raw = expression(literal, "multiLineStringLiteral")?;
            (text(operation) == ".trimIndent()" && inconsistent(raw)).then(|| Hit::at(raw.span))
        })
        .collect()
}

fn inconsistent(raw: &SyntaxNode) -> bool {
    let content: String = raw.children.iter().filter(|part| part.kind == "multiLineStringContent").map(text).collect();
    let mut lines: Vec<&str> = content.split('\n').collect();
    let Some(closing) = lines.pop() else { return false };
    if lines.len() < 2 || !lines[0].is_empty() || !closing.chars().all(char::is_whitespace) {
        return false;
    }
    let indents: Vec<&str> = lines[1..].iter().filter(|line| !line.trim().is_empty()).map(|line| &line[..line.len() - line.trim_start().len()]).collect();
    let mixed = indents.iter().any(|indent| indent.contains('\t') && indent.contains(' ')) || (indents.iter().any(|i| i.contains('\t')) && indents.iter().any(|i| i.contains(' ')));
    mixed || indents.iter().any(|indent| indent.len() < closing.len())
}
