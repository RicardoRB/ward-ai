//! The methods of this file that override a method of a supertype of this file.
use super::Unit;
use super::model::{Method, Type};

/// An override and the method of a supertype in this file that it overrides.
pub(super) struct Pair<'a> {
    pub ty: &'a Type<'a>,
    pub method: &'a Method<'a>,
    pub super_type: &'a Type<'a>,
    pub overridden: &'a Method<'a>,
}

/// The pairs of the file, for each type, its supertypes declared in the file and the methods that
/// match by name and arity when exactly one does.
pub(super) fn pairs<'a>(unit: &'a Unit<'a>) -> Vec<Pair<'a>> {
    let mut pairs = Vec::new();
    for ty in &unit.types {
        for name in &ty.supertypes {
            if let Some(parent) = unit.types.iter().find(|candidate| &candidate.name == name) {
                add(ty, parent, &mut pairs);
            }
        }
    }
    pairs
}

fn add<'a>(ty: &'a Type<'a>, parent: &'a Type<'a>, pairs: &mut Vec<Pair<'a>>) {
    for method in &ty.methods {
        let mut found = parent.methods.iter().filter(|candidate| {
            !candidate.constructor
                && !method.constructor
                && candidate.name == method.name
                && candidate.params.len() == method.params.len()
        });
        if let (Some(overridden), None) = (found.next(), found.next()) {
            pairs.push(Pair {
                ty,
                method,
                super_type: parent,
                overridden,
            });
        }
    }
}
