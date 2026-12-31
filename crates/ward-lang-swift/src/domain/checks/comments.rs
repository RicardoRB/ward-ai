//! Checks of comments, as `SwiftOrphanedDocCommentCheck` finds them.
use super::trees::{descendants, leaves, token};
use std::collections::HashSet;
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
            || (text.starts_with("/**") && !text.starts_with("/***") && text != "/**/"))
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

/// `swift-local-doc-comment`: a documentation comment inside the body of a function, other than
/// one that documents a function declared there.
#[must_use]
pub fn local_doc_comment(root: &SyntaxNode) -> Vec<Span> {
    let mut documenting = HashSet::new();
    documents_function(root, &mut documenting);
    let mut found: Vec<Span> = ["function_body", "initializer_body"]
        .iter()
        .flat_map(|kind| descendants(root, kind))
        .flat_map(|body| descendants(body, "comment"))
        .filter(|comment| is_doc(comment) && !documenting.contains(&comment.span.start_offset()))
        .map(|comment| comment.span)
        .collect();
    found.sort_by_key(Span::start_offset);
    found.dedup();
    found
}

/// The offsets of the doc comments whose next token starts a function declaration.
fn documents_function(root: &SyntaxNode, documenting: &mut HashSet<usize>) {
    let starts: HashSet<usize> = descendants(root, "function_declaration").into_iter().map(|node| node.span.start_offset()).collect();
    let tokens = leaves(root);
    for comment in descendants(root, "comment").into_iter().filter(|comment| is_doc(comment)) {
        let next = tokens.partition_point(|leaf| leaf.span.start_offset() < comment.span.end_offset());
        if tokens.get(next).is_some_and(|leaf| starts.contains(&leaf.span.start_offset())) {
            documenting.insert(comment.span.start_offset());
        }
    }
}
