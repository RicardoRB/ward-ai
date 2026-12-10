//! Compares two nodes by what they say, not by where they are written.
use crate::domain::document::DocNode;

/// Whether both nodes have the same kind, text, entries and items.
#[must_use]
pub fn equal(first: &DocNode, second: &DocNode) -> bool {
    first.kind == second.kind
        && first.text == second.text
        && same_entries(first, second)
        && same_items(&first.items, &second.items)
}

fn same_entries(first: &DocNode, second: &DocNode) -> bool {
    first.entries.len() == second.entries.len()
        && first
            .entries
            .iter()
            .all(|entry| second.get(&entry.key).is_some_and(|value| equal(&entry.value, value)))
}

fn same_items(first: &[DocNode], second: &[DocNode]) -> bool {
    first.len() == second.len() && first.iter().zip(second).all(|(a, b)| equal(a, b))
}
