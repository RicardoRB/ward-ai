//! The documentation comment before a declaration, read as XML.

use super::xml::{Content, Element, parse};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The documentation comments before a declaration, and what they say.
pub(super) struct Doc<'a> {
    /// The first comment of the block, where a finding is reported.
    pub(super) first: &'a SyntaxNode,
    /// The content of the block; `None` when it is not well formed XML.
    pub(super) content: Option<Vec<Content>>,
}

/// Whether `comment` is a documentation comment: `///` but not `////`, or `/**` but not `/***`.
pub(super) fn is_documentation(comment: &SyntaxNode) -> bool {
    let body = text(comment);
    let line = body.strip_prefix("///").is_some_and(|rest| !rest.starts_with('/'));
    let block = body.strip_prefix("/**").is_some_and(|rest| !rest.starts_with(['*', '/']));
    comment.kind == "comment" && (line || block)
}

impl<'a> Doc<'a> {
    /// The documentation of the comments, or `None` when there are none.
    pub(super) fn read(comments: &[&'a SyntaxNode]) -> Option<Self> {
        let first = *comments.first()?;
        let lines: Vec<String> = comments.iter().flat_map(|comment| comment_lines(&text(comment))).collect();
        let content = parse(&lines.join("\n"));
        Some(Self { first, content })
    }

    /// The elements written at the top of the block, in order.
    pub(super) fn elements(&self) -> Vec<&Element> {
        self.content
            .iter()
            .flatten()
            .filter_map(|part| if let Content::Element(element) = part { Some(element) } else { None })
            .collect()
    }

    /// The top-level elements called `name`.
    pub(super) fn named(&self, name: &str) -> Vec<&Element> {
        self.elements().into_iter().filter(|element| element.name == name).collect()
    }

    /// Whether the block takes its content from elsewhere (`inheritdoc` or `include`), so it has
    /// no content of its own to check.
    pub(super) fn borrows(&self) -> bool {
        !self.named("inheritdoc").is_empty() || !self.named("include").is_empty()
    }
}

/// The lines of one comment without `///`, or without `/**`, `*/` and the leading `*` of a line.
fn comment_lines(comment: &str) -> Vec<String> {
    if let Some(rest) = comment.strip_prefix("///") {
        return vec![rest.to_owned()];
    }
    let inner = comment.strip_prefix("/**").unwrap_or(comment);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    inner
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            trimmed.strip_prefix('*').unwrap_or(trimmed).to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::comment_lines;

    #[test]
    fn a_line_comment_loses_its_slashes() {
        assert_eq!(comment_lines("/// <summary>A.</summary>"), vec![" <summary>A.</summary>"]);
    }

    #[test]
    fn a_block_comment_loses_its_markers_and_leading_stars() {
        assert_eq!(comment_lines("/** <summary>\n * A.\n </summary> */"), vec!["<summary>", " A.", "</summary> "]);
    }
}
