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
