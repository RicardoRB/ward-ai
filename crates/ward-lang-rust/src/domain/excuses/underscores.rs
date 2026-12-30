//! A read of a `_name` that the underscore is right for: the name is only written there, or every read of it in its
//! function is compiled only under a `cfg`, so that without the underscore the binding is unused in other builds.
use super::{Place, at_places, attributes, place};
use crate::domain::trees::text;
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub fn used_underscore_binding(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    let mut read_in_every_build = HashSet::new();
    let mut conditional = Vec::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind != "expression" {
            return;
        }
        if assigned(node, above) {
            excused.insert(place(node));
            return;
        }
        let function = above.iter().rposition(|one| one.kind == "function_");
        let scope = function.map_or((0, 0), |at| place(above[at]));
        let within = &above[function.map_or(0, |at| at + 1)..];
        let under_cfg = within
            .iter()
            .copied()
            .chain([node])
            .any(compiled_under_cfg);
        let binding = (scope, text(node));
        if under_cfg {
            conditional.push((binding, place(node)));
        } else {
            read_in_every_build.insert(binding);
        }
    });
    excused.extend(conditional.into_iter().filter(|(binding, _)| !read_in_every_build.contains(binding)).map(|(_, at)| at));
    excused
}

/// Whether a `cfg` attribute is written on `node`. The grammar puts the attribute of a statement on the first
/// expression of the statement, so a statement is read down its first children.
fn compiled_under_cfg(node: &SyntaxNode) -> bool {
    let conditional = |one: &SyntaxNode| attributes(one).any(|name| name == "cfg" || name == "cfg_attr");
    conditional(node)
        || node.kind == "statement"
            && std::iter::successors(node.children.iter().next(), |one| one.children.iter().next()).any(conditional)
}

/// Whether `node` is the left side of an assignment.
fn assigned(node: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    above.last().is_some_and(|parent| {
        matches!(parent.children.as_slice(), [left, operator, _] if std::ptr::eq(left, node) && text(operator) == "=")
    })
}
