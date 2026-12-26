//! The write ends of one C# body: a write is ordered at the end of its assignment, so `x = F(x)`
//! reads `x` before it writes it.

use crate::domain::syntax::{ASSIGNMENT_PARTS, has_token, name, sole_descendant};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The end of each initialized declarator and plain assignment, by the start of the name it
/// writes.
pub fn write_ends(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    if node.kind == "local_variable_declarator" && has_token(node, "=") {
        if let Some(found) = name(node) {
            ends.insert(found.span.start_offset(), node.span.end_offset());
        }
    } else if node.kind == "expression"
        && node.children.len() == ASSIGNMENT_PARTS
        && let Some(found) = sole_descendant(&node.children[0], "simple_name").and_then(name)
    {
        ends.insert(found.span.start_offset(), node.span.end_offset());
    }
    for c in &node.children {
        write_ends(c, ends);
    }
}
