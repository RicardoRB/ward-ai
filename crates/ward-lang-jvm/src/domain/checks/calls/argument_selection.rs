//! A call whose arguments are named after each other's parameters: two arguments written as plain
//! names, each equal to the name of the parameter the other one is passed to, so they are swapped.
//! A swap the same member also makes the straight way, as a symmetry test or a both-ways lookup
//! does, is meant.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// What the check reads: the call target, with the names of its parameters.
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

fn is_name(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && !written.starts_with(|c: char| c.is_ascii_digit())
}

/// The argument written as a plain name, or as a field of `this`: the name it carries.
fn named(written: &str) -> Option<&str> {
    let name = written.strip_prefix("this.").unwrap_or(written);
    is_name(name).then_some(name)
}

/// The members of a type, one of which bounds the search for the straight call.
const MEMBERS: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];

/// A call to a method whose parameter names are known, with two arguments that carry each
/// other's parameter name.
pub fn swapped_arguments() -> TypedFind {
    Box::new(|root, types| {
        let comments: Vec<&SyntaxNode> = all_descendants(root).into_iter().filter(|n| n.kind == "comment").collect();
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| swaps(visit, types, &comments))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn swaps(visit: &Visit, types: &UnitTypeFacts, comments: &[&SyntaxNode]) -> bool {
    let Some(target) = types.call_target(&visit.node.span).filter(|t| !t.is_varargs) else {
        return false;
    };
    let given = arguments(visit.node);
    let names = &target.parameter_names;
    if names.len() != given.len() || given.len() < 2 {
        return false;
    }
    let carried: Vec<Option<&str>> = given.iter().map(|g| named(g)).collect();
    (0..names.len()).any(|i| {
        (i + 1..names.len()).any(|j| {
            names[i] != names[j]
                && carried[i] == Some(names[j].as_str())
                && carried[j] == Some(names[i].as_str())
                && !labelled(visit.node, comments, names, (i, j))
                && !made_straight(visit, types, target, (i, j), &given)
        })
    })
}

/// Whether both arguments carry a block comment that names the parameter it is passed to, which
/// says that the order is meant.
fn labelled(call: &SyntaxNode, comments: &[&SyntaxNode], names: &[String], (i, j): (usize, usize)) -> bool {
    let arguments = call_arguments(call);
    let labels = |at: usize| {
        let from = at.checked_sub(1).map_or(call.span.start_offset(), |before| arguments[before].span.end_offset());
        let to = arguments.get(at + 1).map_or(call.span.end_offset(), |after| after.span.start_offset());
        comments
            .iter()
            .filter(|c| c.span.start_offset() >= from && c.span.end_offset() <= to)
            .any(|c| {
                let written = c.fields.get("text").map_or("", String::as_str);
                let inner = written.strip_prefix("/*").and_then(|rest| rest.strip_suffix("*/"));
                inner.is_some_and(|label| label.trim().trim_end_matches('=').trim_end() == names[at])
            })
    };
    labels(i) && labels(j)
}

fn arguments(call: &SyntaxNode) -> Vec<String> {
    call_arguments(call).into_iter().map(text).collect()
}

/// Whether the member around the call also calls the same method with the two swapped arguments
/// at each other's position.
fn made_straight(
    visit: &Visit,
    types: &UnitTypeFacts,
    target: &CallTarget,
    (i, j): (usize, usize),
    given: &[String],
) -> bool {
    let member = visit.ancestors.iter().rev().find(|node| MEMBERS.contains(&node.kind.as_str()));
    member.is_some_and(|member| {
        all_descendants(member)
            .into_iter()
            .filter(|node| node.kind == "expression")
            .filter(|node| types.call_target(&node.span).is_some_and(|other| same_method(other, target)))
            .map(arguments)
            .any(|other| other.len() == given.len() && other[i] == given[j] && other[j] == given[i])
    })
}

fn same_method(one: &CallTarget, other: &CallTarget) -> bool {
    let owner = |target: &CallTarget| target.declaring_type.as_ref().map(|t| t.name.clone());
    one.name == other.name
        && owner(one) == owner(other)
        && one.parameters == other.parameters
        && one.parameter_names == other.parameter_names
}
