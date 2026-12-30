//! The rules about `@RequiresNonNull` and `@EnsuresNonNull` contracts of one file.
use super::flow::{self, call};
use super::model::{Method, Type};
use super::syntax::{self, Notes};
use super::values::shadowed;
use super::{Unit, hit};
use crate::domain::checks::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

pub(super) const REQUIRES: &str = "RequiresNonNull";
pub(super) const ENSURES: &str = "EnsuresNonNull";
const ENSURES_IF: &str = "EnsuresNonNullIf";

/// The field names that the annotations named `name` list.
pub(super) fn values(notes: &Notes<'_>, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for note in notes.nodes.iter().filter(|n| syntax::simple_name(n) == name) {
        for value in strings(note) {
            if !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out
}

/// The fields that the contracts make non-null in `method`: those it requires of its caller, and
/// those that a method of `ty` it calls ensures, always or when it returns true.
pub(super) fn held_by_contract(ty: &Type<'_>, method: &Method<'_>) -> BTreeSet<String> {
    let mut held: BTreeSet<String> = values(&method.notes, REQUIRES).into_iter().collect();
    let calls = syntax::expressions(method.body).into_iter().filter_map(call);
    for found in calls.filter(|found| found.receiver.is_empty() || found.receiver == "this") {
        let callees = ty
            .methods
            .iter()
            .filter(|callee| callee.name == found.name && callee.params.len() == found.args.len());
        for callee in callees {
            held.extend(values(&callee.notes, ENSURES));
            held.extend(values(&callee.notes, ENSURES_IF));
        }
    }
    held
}

pub(super) fn strings(annotation: &SyntaxNode) -> Vec<String> {
    leaves(annotation)
        .into_iter()
        .map(leaf_text)
        .filter(|written| written.len() > 1 && written.starts_with('"') && written.ends_with('"'))
        .map(|written| {
            let value = &written[1..written.len() - 1];
            value.strip_prefix("this.").unwrap_or(value).to_owned()
        })
        .collect()
}

fn field_names(ty: &Type<'_>, nullable_only: bool) -> BTreeSet<String> {
    ty.fields
        .iter()
        .filter(|field| !nullable_only || field.notes.nullable())
        .map(|field| field.name.clone())
        .collect()
}

/// A contract that names something that is not a field of the type.
pub(super) fn annotation_value_invalid(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in unit.types.iter().filter(|ty| ty.supertypes.is_empty()) {
        let fields = field_names(ty, false);
        for note in ty.methods.iter().flat_map(|method| method.notes.nodes.iter()) {
            let name = syntax::simple_name(note);
            if name == REQUIRES || name == ENSURES {
                hits.extend(
                    strings(note)
                        .into_iter()
                        .filter(|value| !value.contains('.') && !fields.contains(value))
                        .map(|value| hit(note, value)),
                );
            }
        }
    }
    hits
}

/// A method that ensures a field is non-null and never sets it.
pub(super) fn postcondition_not_satisfied(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for method in unit.types.iter().flat_map(|ty| ty.methods.iter()) {
        if method.body.is_none() {
            continue;
        }
        let hidden = shadowed(method);
        hits.extend(
            values(&method.notes, ENSURES)
                .into_iter()
                .filter(|field| !field.contains('.'))
                .filter(|field| !flow::assigns(method.body, field, &hidden))
                .map(|field| hit(method.node, field)),
        );
    }
    hits
}

/// A call of a method that requires a nullable field to be non-null, with no check of it.
pub(super) fn precondition_not_satisfied(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for caller in ty.methods.iter().filter(|method| method.body.is_some()) {
            check_calls(ty, caller, &mut hits);
        }
    }
    hits
}

fn check_calls(ty: &Type<'_>, caller: &Method<'_>, hits: &mut Vec<Hit>) {
    let guarded = flow::guarded(caller);
    let nullable = field_names(ty, true);
    let held = values(&caller.notes, REQUIRES);
    for expression in syntax::expressions(caller.body) {
        let Some(found) = call(expression) else {
            continue;
        };
        if !(found.receiver.is_empty() || found.receiver == "this") {
            continue;
        }
        for callee in &ty.methods {
            if callee.name != found.name || callee.params.len() != found.args.len() {
                continue;
            }
            hits.extend(
                values(&callee.notes, REQUIRES)
                    .into_iter()
                    .filter(|field| nullable.contains(field) && !guarded.contains(field))
                    .filter(|field| !held.contains(field))
                    .map(|field| hit(expression, field)),
            );
        }
    }
}
