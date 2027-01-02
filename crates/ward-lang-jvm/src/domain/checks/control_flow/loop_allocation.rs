//! An object or array created inside a loop, except directly in a `throw` or `return`, in a
//! statement followed by `break`, as an array element's value, or as an argument to a method of
//! a collection. The initialiser of a `for` and the iterated expression of a for-each are not
//! inside the loop. A receiver of unknown type does not get the collection exemption.
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const LOOPS: [&str; 3] = ["'for'", "'while'", "'do'"];
const OUTSIDE_PARTS: [&str; 2] = ["enhancedForControl", "forInit"];
const EXITS: [&str; 2] = ["'throw'", "'return'"];
const COLLECTION: &str = "java.util.Collection";

/// What the check reads: expressions with their type and members.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Type, FactKind::Members])
}

/// The finder of the `loop-allocation` check.
pub fn loop_allocation() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "creator")
            .iter()
            .filter(|visit| in_loop(&visit.ancestors) && !allowed(&visit.ancestors, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn first_kind_in(node: &SyntaxNode, kinds: &[&str]) -> bool {
    node.children
        .first()
        .is_some_and(|first| kinds.contains(&first.kind.as_str()))
}

fn in_loop(up: &[&SyntaxNode]) -> bool {
    up.iter().enumerate().rev().any(|(index, node)| {
        node.kind == "statement" && first_kind_in(node, &LOOPS) && !outside_body(&up[index + 1..])
    })
}

fn outside_body(below: &[&SyntaxNode]) -> bool {
    matches!(below, [control, part, ..]
        if control.kind == "forControl" && OUTSIDE_PARTS.contains(&part.kind.as_str()))
}

fn allowed(up: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    exits(up) || break_follows(up) || array_element_value(up) || collection_argument(up, types)
}

fn exits(up: &[&SyntaxNode]) -> bool {
    up.len().checked_sub(2).and_then(|at| up.get(at)).is_some_and(|statement| {
        statement.kind == "statement" && first_kind_in(statement, &EXITS)
    })
}

fn break_follows(up: &[&SyntaxNode]) -> bool {
    (1..up.len())
        .rev()
        .find(|i| up[*i].kind == "blockStatement")
        .is_some_and(|i| next_is_break(up[i - 1], up[i]))
}

fn next_is_break(block: &SyntaxNode, statement: &SyntaxNode) -> bool {
    let siblings = &block.children;
    siblings
        .iter()
        .position(|s| std::ptr::eq(s, statement))
        .and_then(|at| siblings.get(at + 1))
        .is_some_and(|next| next.children.iter().any(|c| first_kind_in(c, &["'break'"])))
}

fn array_element_value(up: &[&SyntaxNode]) -> bool {
    (1..up.len()).rev().find_map(|i| assignment_target(up[i - 1], up[i])) == Some(true)
}

/// For an assignment whose right side is `value`: whether its target is an array element.
fn assignment_target(node: &SyntaxNode, value: &SyntaxNode) -> Option<bool> {
    let [target, assign, right] = node.children.as_slice() else {
        return None;
    };
    (node.kind == "expression" && assign.kind == "'='" && std::ptr::eq(right, value))
        .then(|| target.children.get(1).is_some_and(|c| c.kind == "'['"))
}

fn collection_argument(up: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    (2..up.len()).rev().any(|i| {
        let (call, access) = (up[i - 1], up[i - 2]);
        let [receiver, _, right] = access.children.as_slice() else {
            return false;
        };
        up[i].kind == "arguments"
            && call.kind == "methodCall"
            && access.kind == "expression"
            && std::ptr::eq(right, call)
            && is_collection(receiver, types)
    })
}

fn is_collection(receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&receiver.span)
        .is_some_and(|ty| ty.name == COLLECTION)
        || types.members_of(&receiver.span).is_some_and(|members| {
            members
                .ancestors
                .iter()
                .any(|ancestor| ancestor.name == COLLECTION)
        })
}
