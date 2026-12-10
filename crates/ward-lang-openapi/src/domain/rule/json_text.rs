//! `JSON.stringify` of a node, which two requirements are compared by.
use super::javascript;
use crate::domain::document::{DocNode, Kind};

/// Writes the node without spaces, keys in file order.
pub(super) fn write(node: &DocNode) -> String {
    match node.kind {
        Kind::Object => {
            let members: Vec<String> = node
                .entries
                .iter()
                .map(|entry| format!("{}:{}", javascript::print_text(&entry.key), write(&entry.value)))
                .collect();
            format!("{{{}}}", members.join(","))
        }
        Kind::Array => {
            let items: Vec<String> = node.items.iter().map(write).collect();
            format!("[{}]", items.join(","))
        }
        _ => javascript::print(node),
    }
}
