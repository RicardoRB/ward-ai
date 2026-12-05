//! Compares nodes by what they hold, ignoring where they are written.
use crate::domain::document::DocNode;

/// Tells whether two nodes hold the same value: same kind, text, entries and items.
pub(super) fn same(left: &DocNode, right: &DocNode) -> bool {
    left.kind == right.kind
        && left.text == right.text
        && same_entries(left, right)
        && left.items.len() == right.items.len()
        && left.items.iter().zip(&right.items).all(|(a, b)| same(a, b))
}

fn same_entries(left: &DocNode, right: &DocNode) -> bool {
    left.entries.len() == right.entries.len()
        && left
            .entries
            .iter()
            .all(|entry| right.get(&entry.key).is_some_and(|other| same(&entry.value, other)))
}
