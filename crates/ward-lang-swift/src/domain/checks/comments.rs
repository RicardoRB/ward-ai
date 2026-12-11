//! Checks of comments, as `SwiftOrphanedDocCommentCheck` finds them.
use super::trees::{descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-orphaned-doc-comment`: a run of doc comments followed by a plain comment, so the doc
/// comment documents nothing.
#[must_use]
pub fn orphaned_doc_comment(root: &SyntaxNode) -> Vec<Span> {
    let mut items = leaves(root);
    items.extend(descendants(root, "comment"));
    items.sort_by_key(|item| item.span.start_offset());
    let mut found = Vec::new();
    let mut index = 0;
    while index < items.len() {
        let next = index + items[index..].iter().take_while(|item| is_doc(item)).count();
        if next == index {
            index += 1;
        } else if items.get(next).is_some_and(|item| item.kind == "comment" && !is_doc(item)) {
            found.push(items[index].span);
            index = next + 1;
        } else {
            index = next;
        }
    }
    found
}

/// Whether `item` is a `///` or `/**` documentation comment.
#[must_use]
pub fn is_doc(item: &SyntaxNode) -> bool {
    let text = token(item).unwrap_or("");
    item.kind == "comment"
        && ((text.starts_with("///") && !text.starts_with("////"))
            || (text.starts_with("/**") && !text.starts_with("/***")))
}

/// `swift-trailing-comment`: a comment that follows code on its line.
#[must_use]
pub fn trailing_comment(root: &SyntaxNode) -> Vec<Span> {
    let code = leaves(root);
    descendants(root, "comment")
        .into_iter()
        .filter(|comment| {
            let at = code.partition_point(|leaf| leaf.span.start_offset() < comment.span.start_offset());
            at.checked_sub(1)
                .and_then(|index| code.get(index))
                .is_some_and(|before| before.span.end_line() == comment.span.start_line())
        })
        .map(|comment| comment.span)
        .collect()
}

/// `swift-local-doc-comment`: a documentation comment inside the body of a function.
#[must_use]
pub fn local_doc_comment(root: &SyntaxNode) -> Vec<Span> {
    let mut found: Vec<Span> = ["function_body", "initializer_body"]
        .iter()
        .flat_map(|kind| descendants(root, kind))
        .flat_map(|body| descendants(body, "comment"))
        .filter(|comment| is_doc(comment))
        .map(|comment| comment.span)
        .collect();
    found.sort_by_key(Span::start_offset);
    found.dedup();
    found
}
