//! The excuse of a rule about an iterator adapter that a `Stream` also has.
use super::Place;
use crate::domain::trees::{leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// `filter_map` in a file that names what gives a stream its adapters. The file alone decides: no name is followed
/// to what it is bound to.
pub fn filter_map_bool_then(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut all = Vec::new();
    leaves(root, &mut all);
    let streams = all.into_iter().any(|one| matches!(text(one).as_str(), "StreamExt" | "tokio_stream"));
    if streams { matched.clone() } else { BTreeSet::new() }
}
