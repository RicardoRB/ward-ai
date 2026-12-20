//! Where a node starts and ends in the file, which the checks on blocks and annotations share.

use super::helpers::of_kinds;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The offsets where a node starts and ends.
pub(super) type Extent = (usize, usize);

/// The extent of `node`, none for a node without a token.
pub(super) fn extent(node: &SyntaxNode) -> Option<Extent> {
    let words = leaves(node);
    words.first().zip(words.last()).map(|(head, tail)| (head.span.start_offset(), tail.span.end_offset()))
}

/// Whether `span` lies inside one of `extents`.
pub(super) fn within(span: &Span, extents: &[Extent]) -> bool {
    extents.iter().any(|(from, to)| *from <= span.start_offset() && span.end_offset() <= *to)
}

/// The blocks of the `if TYPE_CHECKING:` statements, which never run.
pub(super) fn type_checking_blocks(root: &SyntaxNode) -> Vec<Extent> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter(|visit| {
            let condition = text(&visit.node.children[1]);
            let condition = condition.trim();
            condition == "TYPE_CHECKING" || condition.ends_with(".TYPE_CHECKING")
        })
        .filter_map(|visit| visit.node.children.iter().find(|c| c.kind == "block").and_then(extent))
        .collect()
}
