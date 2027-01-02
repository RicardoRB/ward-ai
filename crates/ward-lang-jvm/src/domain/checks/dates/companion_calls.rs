//! Calls to a part of a value that only make sense with the other part: `getNano()` without
//! `getSeconds()`, or `getDays()` with no look at the months and years of a period.
use crate::domain::checks::dates::divided_part::is_divided;
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const SCOPES: [&str; 3] = ["methodDeclaration", "constructorDeclaration", "classBodyDeclaration"];

/// What the check reads from the facts.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// The name a call expression calls, `None` for any other expression.
fn called(expression: &SyntaxNode) -> Option<String> {
    kid(kid(expression, "methodCall")?, "identifier").map(text)
}

fn resolves(declaring: &BTreeSet<String>, expression: &SyntaxNode, name: &str, types: &UnitTypeFacts) -> bool {
    types.call_target(&expression.span).is_some_and(|target| {
        target.name == name && target.declaring_type.as_ref().is_some_and(|owner| declaring.contains(&owner.name))
    })
}

/// A call of one of `names` on one of the `declaring` types, in a method that calls none of the
/// `companions` of that type. With `divided_alone`, a part that is divided or reduced by a modulus
/// stands alone.
pub fn call_without_companion(
    declaring: BTreeSet<String>,
    names: BTreeSet<String>,
    companions: BTreeSet<String>,
    divided_alone: bool,
) -> TypedFind {
    Box::new(move |root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == EXPRESSION) {
            let Some(name) = called(visit.node).filter(|name| names.contains(name)) else { continue };
            if !resolves(&declaring, visit.node, &name, types) {
                continue;
            }
            let scope = visit.ancestors.iter().rev().find(|a| SCOPES.contains(&a.kind.as_str())).copied().unwrap_or(root);
            let paired = all_descendants(scope).into_iter().any(|node| {
                called(node).is_some_and(|other| companions.contains(&other) && resolves(&declaring, node, &other, types))
            });
            if !paired && !(divided_alone && is_divided(visit.node, &visit.ancestors)) {
                found.push(visit.node.span);
            }
        }
        found
    })
}
