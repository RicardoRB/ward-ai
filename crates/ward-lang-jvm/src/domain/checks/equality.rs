//! The `equals(Object)` a value of a type uses, read from the member facts.
use ward_analysis_api::domain::types::{CallTarget, TypeKind, TypeMembers, TypeShape};

const OBJECT: &str = "java.lang.Object";
const EQUALS: &str = "equals";

/// Whether `target` is `equals(Object)`.
fn is_object_equals(target: &CallTarget) -> bool {
    target.name == EQUALS
        && !target.is_static
        && matches!(target.parameters.as_slice(), [only] if only.name == OBJECT && only.array_depth == 0)
}

/// Whether `target` is an abstract method of an interface the type derives from.
fn is_abstract_in_interface(members: &TypeMembers, target: &CallTarget) -> bool {
    target.is_abstract == Some(true)
        && target.declaring_type.as_ref().is_some_and(|declaring| {
            members.ancestors.iter().zip(&members.ancestor_kinds).any(|(a, kind)| a.name == declaring.name && *kind == TypeKind::Interface)
        })
}

/// The `equals(Object)` a type of the kind `shape` with `members` inherits: the first inherited
/// one, without the abstract ones of interfaces when the type is not an interface itself.
#[must_use]
pub fn inherited_equals<'a>(members: &'a TypeMembers, shape: Option<&TypeShape>) -> Option<&'a CallTarget> {
    let interface = shape.is_some_and(|shape| shape.kind == TypeKind::Interface);
    members.inherited_methods.iter().filter(|m| is_object_equals(m)).find(|m| interface || !is_abstract_in_interface(members, m))
}

/// The `equals(Object)` a value of the type uses: the declared one, else the inherited one. A
/// value of an interface type may be of a class with another one.
#[must_use]
pub fn equals_of<'a>(members: &'a TypeMembers, shape: Option<&TypeShape>) -> Option<&'a CallTarget> {
    members.methods.iter().find(|m| is_object_equals(m)).or_else(|| inherited_equals(members, shape))
}

/// Whether `target` is an `equals(Object)` that compares nothing but identity.
#[must_use]
pub fn is_identity(target: &CallTarget) -> bool {
    target.declaring_type.as_ref().is_some_and(|declaring| declaring.name == OBJECT)
        || target.equals_body.as_ref().is_some_and(|body| body.identity)
}
