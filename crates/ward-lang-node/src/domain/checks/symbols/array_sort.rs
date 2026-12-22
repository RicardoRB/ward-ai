//! Reports `sort()` and `toSorted()` without a compare function, like typescript-eslint
//! `require-array-sort-compare`. A typed array sorts by number, so one written inline, or held in
//! a variable, parameter or field that declares it, is not reported.
//!
//! shortcut: a typed array returned by a call (`bytes.subarray(1)`, a function declared to return
//! one) or named by a type alias is still reported at low certainty; reading type facts would
//! cover it.

use super::tree::dotted_name;
use crate::domain::checks::scoped::support::{ViewedCheck, sort_by_start};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";
const TYPED_ARRAYS: [&str; 12] = [
    "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array",
    "Uint32Array", "Float16Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array",
];
/// The nodes that declare a name that may carry a type or an initial value.
const DECLARATIONS: [&str; 5] =
    ["variableDeclaration", "formalParameterArg", "parameter", "propertyMemberDeclaration", "fieldDefinition"];
const CLASSES: [&str; 2] = ["classDeclaration", "classExpression"];

/// The check with the message of each finding.
#[derive(Debug, Clone)]
pub struct ArraySortCompareCheck(pub String);

impl ViewedCheck for ArraySortCompareCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let typed: BTreeSet<usize> = visits(root, &|kind| DECLARATIONS.contains(&kind))
            .into_iter()
            .filter(|visit| declares_typed_array(visit.node))
            .filter_map(|visit| declared_name(visit.node).map(|name| name.span.start_offset()))
            .collect();
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            let Some(receiver) = sorted_receiver(visit.node) else { continue };
            if is_typed_value(receiver) || holds_typed(receiver, &visit.ancestors, view, &typed) {
                continue;
            }
            let certainty = if starts_with_number(receiver) { Certainty::High } else { Certainty::Low };
            found.push(RuleMatch::at(visit.node.span, self.0.clone()).with_certainty(certainty));
        }
        sort_by_start(&mut found);
        found
    }
}

/// The receiver of `receiver.sort()` or `receiver.toSorted()`.
fn sorted_receiver(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else { return None };
    let [receiver, dot, member] = callee.children.as_slice() else { return None };
    let sorts = matches!(joined(member).as_str(), "sort" | "toSorted");
    (arguments.kind == "arguments" && joined(arguments) == "()" && joined(dot) == "." && sorts).then_some(receiver)
}

fn joined(node: &SyntaxNode) -> String {
    leaves(node).iter().map(|leaf| leaf_text(leaf)).collect()
}

/// `new T(...)`, `T.from(...)` or `T.of(...)` for a typed array `T`.
fn is_typed_value(value: &SyntaxNode) -> bool {
    match value.children.as_slice() {
        [new, name, ..] if leaf_text(new) == "new" => TYPED_ARRAYS.contains(&joined(name).as_str()),
        [callee, arguments] if arguments.kind == "arguments" => dotted_name(callee).is_some_and(|name| {
            name.split_once('.').is_some_and(|(owner, member)| TYPED_ARRAYS.contains(&owner) && matches!(member, "from" | "of"))
        }),
        _ => false,
    }
}

fn declared_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    leaves(declaration).into_iter().find(|leaf| leaf.kind == "Identifier")
}

/// Whether the declaration writes a typed array as the whole type (`Uint8Array<ArrayBuffer>`, not
/// `Uint8Array[]`) or as the initial value.
fn declares_typed_array(declaration: &SyntaxNode) -> bool {
    // a class field and a parameter property keep their type and value one level down
    let parts = declaration.children.iter().flat_map(|child| {
        let nested = if child.kind == "typeAnnotation" { &[][..] } else { &child.children[..] };
        std::iter::once(child).chain(nested)
    });
    parts.into_iter().any(|part| match part.kind.as_str() {
        "typeAnnotation" => annotates_typed_array(part),
        EXPRESSION => is_typed_value(part),
        _ => false,
    })
}

/// The last child of each node on the way down from `node`, while there is only one.
fn only_descendants(node: Option<&SyntaxNode>) -> impl Iterator<Item = &SyntaxNode> {
    std::iter::successors(node, |node| match node.children.as_slice() {
        [only] => Some(only),
        _ => None,
    })
}

fn annotates_typed_array(annotation: &SyntaxNode) -> bool {
    only_descendants(annotation.children.last())
        .find(|node| node.kind == "typeReference")
        .and_then(|reference| reference.children.first())
        .is_some_and(|name| TYPED_ARRAYS.contains(&joined(name).as_str()))
}

/// Whether the receiver is a name, or a `this.name` field, declared as a typed array.
fn holds_typed(receiver: &SyntaxNode, ancestors: &[&SyntaxNode], view: &ScopeView, typed: &BTreeSet<usize>) -> bool {
    let Some(name) = dotted_name(receiver) else { return false };
    if let Some(field) = name.strip_prefix("this.") {
        return ancestors.iter().rev().find(|node| CLASSES.contains(&node.kind.as_str())).is_some_and(|class| {
            visits(class, &|kind| DECLARATIONS.contains(&kind) && kind != "variableDeclaration")
                .into_iter()
                .filter_map(|visit| declared_name(visit.node))
                .any(|declared| leaf_text(declared) == field && typed.contains(&declared.span.start_offset()))
        });
    }
    let Some(leaf) = first_leaf(receiver) else { return false };
    view.scopes()
        .references()
        .iter()
        .find(|reference| reference.span == leaf.span)
        .and_then(|reference| reference.resolved.as_ref())
        .is_some_and(|binding| typed.contains(&binding.declaration.start_offset()))
}

/// Whether the receiver is an array literal whose first element is a number.
fn starts_with_number(receiver: &SyntaxNode) -> bool {
    let literal = receiver.children.iter().find(|child| child.kind == "arrayLiteral");
    let element = literal.and_then(|literal| visits(literal, &|kind| kind == "arrayElement").into_iter().next());
    only_descendants(element.and_then(|visit| visit.node.children.first())).any(|node| node.kind == "DecimalLiteral")
}
