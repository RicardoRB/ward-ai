//! The rules that compare a method with the method of a type in the same file that it overrides.
use super::Unit;
use super::contracts::{ENSURES, REQUIRES, values};
use super::flow::non_null;
use super::model::Returns;
use super::override_pairs::pairs;
use super::hit;
use crate::domain::checks::finder_checks::Hit;

/// An override that may return null where the overridden method never does.
pub(super) fn return_override(unit: &Unit<'_>) -> Vec<Hit> {
    pairs(unit)
        .iter()
        .filter(|pair| {
            pair.method.notes.nullable()
                && pair.overridden.returns == Returns::Reference
                && non_null(&pair.overridden.notes, pair.super_type.marked, false)
        })
        .map(|pair| hit(pair.method.node, pair.method.name.clone()))
        .collect()
}

/// An override that does not accept null for a parameter that the overridden method accepts.
pub(super) fn param_override(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for pair in pairs(unit) {
        for (param, inherited) in pair.method.params.iter().zip(&pair.overridden.params) {
            if inherited.notes.nullable() && non_null(&param.notes, pair.ty.marked, param.primitive)
            {
                hits.push(hit(param.node, param.name.clone()));
            }
        }
    }
    hits
}

/// An override that requires fields to be non-null that the overridden method does not.
pub(super) fn precondition(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for pair in pairs(unit) {
        let allowed = values(&pair.overridden.notes, REQUIRES);
        for field in values(&pair.method.notes, REQUIRES) {
            if !allowed.contains(&field) {
                hits.push(hit(pair.method.node, field));
            }
        }
    }
    hits
}

/// An override that does not ensure fields to be non-null that the overridden method does.
pub(super) fn postcondition(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for pair in pairs(unit) {
        let ensured = values(&pair.method.notes, ENSURES);
        for field in values(&pair.overridden.notes, ENSURES) {
            if !ensured.contains(&field) {
                hits.push(hit(pair.method.node, field));
            }
        }
    }
    hits
}
