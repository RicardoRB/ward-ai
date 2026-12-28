//! The arguments that a sanitizer cleans, and the parts of a value that a split value covers.

use super::spans::contains;
use super::spec::{Entries, TaintSpec};
use ward_analysis_api::domain::ir::{BasicBlock, FlowSiteKind, Span};

/// The name of the site that marks a value split over several blocks.
pub(super) const SPLIT: &str = "<value-split>";

/// Whether a sanitizer of `spec` in `block` cleans the text at `span`.
pub(super) fn sanitized(block: &BasicBlock, span: Span, spec: &TaintSpec) -> bool {
    arguments(block, spec)
        .iter()
        .any(|argument| contains(*argument, span))
}

/// The arguments of the sanitizer sites of `block`.
pub(super) fn arguments(block: &BasicBlock, spec: &TaintSpec) -> Vec<Span> {
    block
        .sites
        .iter()
        .filter(|site| {
            matches!(
                site.kind,
                FlowSiteKind::Call
                    | FlowSiteKind::MemberRead
                    | FlowSiteKind::QueryPart
                    | FlowSiteKind::Validated
            )
        })
        .filter(|site| spec.first(Entries::Sanitizers, site).is_some())
        .flat_map(|site| site.arguments.iter().copied())
        .collect()
}

/// Whether `block` holds a split value.
pub(super) fn splits(block: &BasicBlock) -> bool {
    block.sites.iter().any(|site| site.name == SPLIT)
}

/// Whether a split value of `block` covers `span`.
pub(super) fn split_covers(block: &BasicBlock, span: Span) -> bool {
    block
        .sites
        .iter()
        .any(|site| site.name == SPLIT && contains(site.span, span))
}
