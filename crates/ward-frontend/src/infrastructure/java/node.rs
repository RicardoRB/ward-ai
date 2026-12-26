//! The rebuilt ANTLR tree that the Java and Kotlin shape passes share: rule nodes made against the
//! budget of the parse. The nodes, the placing of comments and the conversion to the `SyntaxNode`
//! of the analysis API are in `rebuilt`.

use crate::infrastructure::rebuilt;
use crate::infrastructure::source::Src;
use ward_analysis_api::domain::ir::SyntaxNode;

pub(crate) use crate::infrastructure::rebuilt::{Comment, J, UNPLACED, place};

/// A comment between bytes `s` and `e`, with the span `SyntaxSpans.comment` gives it (columns
/// count UTF-16 units, as Java's `String.length` does).
pub(crate) fn comment(src: &Src, s: usize, e: usize) -> Comment {
    // LINE_COMMENT stops before \r; tree-sitter keeps it.
    Comment::at(src, s, src.text[s..e].trim_end_matches('\r'), "comment")
}

/// A rule node. It counts itself and the tokens it holds against the budget of `src`; once that
/// is spent the node is empty and drops its children, so a measuring parse frees what it built.
pub(crate) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let held = children.iter().filter(|c| matches!(c, J::T(_) | J::E(..))).count() as u64;
    // An `UNPLACED` group is not a node of the tree: its children join its parent.
    let own = u64::from(kind != UNPLACED);
    if src.budget.hold(own + held) {
        J::R(kind, children)
    } else {
        J::R(kind, Vec::new())
    }
}

/// Converts the rebuilt tree: tokens and comments carry their text, rules their children.
pub(crate) fn convert(node: &J, src: &Src) -> SyntaxNode {
    rebuilt::convert(node, src, rebuilt::on_token)
}
