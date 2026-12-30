//! What the `equals(Object)` of a class does, with the inherited `equals` it asks resolved along
//! the superclasses.
use super::classes::Classes;
use super::jtype::{JType, OBJECT};
use super::model::{ABSTRACT, JvmClass, JvmMethod, OnlyReturn, RawEquals};
use std::collections::BTreeSet;
use ward_analysis_api::domain::types::EqualsBody;

/// How many superclasses are followed; a longer chain is taken for a cycle.
const DEPTH: usize = 64;

/// What `method` of `owner` does, when it is an `equals(Object)` with a body that can be read.
pub(super) fn equals_body(classes: &Classes, owner: &JvmClass, method: &JvmMethod) -> Option<EqualsBody> {
    if !method.is_object_equals() || method.access & ABSTRACT != 0 {
        return None;
    }
    resolve(classes, owner, method, DEPTH)
}

fn resolve(classes: &Classes, owner: &JvmClass, method: &JvmMethod, depth: usize) -> Option<EqualsBody> {
    if owner.name == OBJECT {
        return Some(EqualsBody { identity: true, ..EqualsBody::default() });
    }
    let raw = method.equals.clone().or_else(|| classes.equals_code(&owner.name))?;
    let asks = raw.only == Some(OnlyReturn::AsksSuper) || raw.requires_super;
    let parent = depth.checked_sub(1).filter(|_| asks).and_then(|depth| inherited(classes, owner, depth));
    Some(joined(raw, parent.unwrap_or_default()))
}

/// The `equals(Object)` the superclasses give `owner`, none when it is abstract or cannot be read.
fn inherited(classes: &Classes, owner: &JvmClass, depth: usize) -> Option<EqualsBody> {
    let mut next = owner.superclass.clone();
    for _ in 0..depth {
        let JType::Class { name, .. } = next? else { return None };
        let class = classes.find(&name)?;
        if let Some(method) = class.methods.iter().find(|m| m.is_object_equals()) {
            return (method.access & ABSTRACT == 0).then(|| resolve(classes, &class, method, depth)).flatten();
        }
        if class.name == OBJECT {
            return Some(EqualsBody { identity: true, ..EqualsBody::default() });
        }
        next = class.superclass.clone();
    }
    None
}

/// The body with what it takes over from the inherited `equals` it asks.
fn joined(raw: RawEquals, parent: EqualsBody) -> EqualsBody {
    let accessors: BTreeSet<String> = raw.accessors.into_iter().chain(parent.accessors).collect();
    let accepts: BTreeSet<String> = raw.accepts.into_iter().chain(parent.accepts).collect();
    EqualsBody {
        accepts: accepts.into_iter().collect(),
        identity: raw.only == Some(OnlyReturn::Identity) || (raw.only == Some(OnlyReturn::AsksSuper) && parent.identity),
        compares_class: raw.compares_class || parent.compares_class,
        accessors: accessors.into_iter().collect(),
    }
}
