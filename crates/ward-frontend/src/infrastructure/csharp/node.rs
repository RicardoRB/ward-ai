//! The rebuilt tree of C#: rule nodes made against the budget of the parse. The nodes, the placing
//! of comments and the conversion to the `SyntaxNode` of the analysis API are in `rebuilt`.

use ward_frontend_core::infrastructure::source::Src;

pub(super) use ward_frontend_core::infrastructure::rebuilt::{Comment, J};

/// A rule node. It counts itself and the tokens it holds against the budget of `src`; once that
/// is spent the node is empty and drops its children, so a measuring parse frees what it built.
pub(super) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let held = children.iter().filter(|c| matches!(c, J::T(_) | J::W(..) | J::E(..))).count() as u64;
    if src.budget.hold(1 + held) {
        J::R(kind, children)
    } else {
        J::R(kind, Vec::new())
    }
}
