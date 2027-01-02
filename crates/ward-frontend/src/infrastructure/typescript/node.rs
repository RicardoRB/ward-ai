//! The rebuilt tree of a TypeScript or JavaScript unit: rule nodes made against the budget of the
//! parse. The nodes, the placing of comments and the conversion to the `SyntaxNode` of the analysis
//! API are in `rebuilt`.

use ward_frontend_core::infrastructure::source::Src;

pub(super) use ward_frontend_core::infrastructure::rebuilt::{Comment, J};

/// A rule node; a child built as `__splice` gives its children to the new node instead.
/// It counts itself and the tokens it holds against the budget of `src`; once that is spent the
/// node is empty and drops its children, so a measuring parse frees what it built.
pub(super) fn r(src: &Src, kind: &'static str, children: Vec<J>) -> J {
    let mut out = Vec::with_capacity(children.len());
    for child in children {
        match child {
            J::R(SPLICE, inner) => out.extend(inner),
            other => out.push(other),
        }
    }
    let held = out.iter().filter(|c| matches!(c, J::T(_) | J::E(..))).count() as u64;
    if kind != SPLICE && !src.budget.hold(1 + held) {
        return J::R(kind, Vec::new());
    }
    J::R(kind, out)
}

/// The kind of a group of nodes that `r` puts into its parent.
pub(super) const SPLICE: &str = "__splice";
