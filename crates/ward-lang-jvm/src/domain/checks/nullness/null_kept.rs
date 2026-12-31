//! What a `@Contract` of a method says about its result when no argument is null, as in
//! `!null -> !null`: such a call of a method that is annotated nullable then gives a value.
use super::contracts::strings;
use super::model::{Method, Type};
use super::syntax;
use std::collections::{BTreeMap, BTreeSet};

/// Per method name and number of parameters, the positions of the arguments that must not be null
/// for the call to give a value. A name and number is listed only when every method of `ty` with
/// them has such a clause.
pub(super) fn kept(ty: &Type<'_>) -> BTreeMap<(String, usize), Vec<usize>> {
    let mut kept: BTreeMap<(String, usize), Option<BTreeSet<usize>>> = BTreeMap::new();
    for method in &ty.methods {
        let needed = needed(method);
        let entry = kept
            .entry((method.name.clone(), method.params.len()))
            .or_insert_with(|| Some(BTreeSet::new()));
        *entry = entry.take().zip(needed).map(|(mut all, own)| {
            all.extend(own);
            all
        });
    }
    kept.into_iter()
        .filter_map(|(key, positions)| positions.map(|all| (key, all.into_iter().collect())))
        .collect()
}

/// The positions that the first clause with a result that is never null constrains to `!null`,
/// when its other constraints accept anything.
fn needed(method: &Method<'_>) -> Option<Vec<usize>> {
    method
        .notes
        .nodes
        .iter()
        .filter(|note| syntax::simple_name(note) == "Contract")
        .flat_map(|note| strings(note))
        .find_map(|value| value.split(';').find_map(|clause| positions(clause, method.params.len())))
}

fn positions(clause: &str, arity: usize) -> Option<Vec<usize>> {
    let (constraints, result) = clause.split_once("->")?;
    if result.trim() != "!null" {
        return None;
    }
    let constraints: Vec<&str> = constraints.split(',').map(str::trim).collect();
    let fits = constraints.len() == arity
        && constraints.iter().all(|one| matches!(*one, "!null" | "_" | "any"));
    fits.then(|| {
        (0..arity)
            .filter(|&at| constraints[at] == "!null")
            .collect()
    })
}
