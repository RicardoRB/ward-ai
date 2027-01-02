//! Whether a type compares by identity anyway, so `==` says the same as `equals`.
use crate::domain::checks::equality::effective_equals::{equals_of, is_identity};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeKind, TypeMembers, UnitTypeFacts};

const OBJECT: &str = "java.lang.Object";
/// The interfaces `String` implements. None of them declares `equals`, and a value behind one may
/// be a string, which compares by content.
const STRING_INTERFACES: [&str; 5] = [
    "java.lang.CharSequence",
    "java.lang.Comparable",
    "java.io.Serializable",
    "java.lang.constant.Constable",
    "java.lang.constant.ConstantDesc",
];

/// Whether what `equals` the operand's type uses cannot be told, because a supertype cannot be
/// read.
pub(super) fn equals_is_unknown(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .members_of(&operand.span)
        .is_some_and(|members| members.unreadable_ancestor)
}

/// Whether the `equals` of the operand's type compares identity only.
pub(super) fn equals_is_identity(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(ty) = types.type_of(&operand.span) else {
        return false;
    };
    let (Some(members), Some(shape)) = (types.members_of(&operand.span), types.shape_of(&operand.span))
    else {
        return false;
    };
    if ty.name == OBJECT
        || STRING_INTERFACES.contains(&ty.name.as_str())
        || members.generated_equals
    {
        return false;
    }
    match shape.kind {
        TypeKind::Record | TypeKind::Annotation => false,
        TypeKind::Interface => !declares_equals(members),
        _ => equals_of(members, Some(shape)).is_some_and(is_identity),
    }
}

/// Whether the interface or one above it declares `equals(Object)`, which gives equality a
/// meaning of its own.
fn declares_equals(members: &TypeMembers) -> bool {
    let own = |method: &CallTarget| {
        method.name == "equals"
            && !method.is_static
            && matches!(method.parameters.as_slice(), [only] if only.name == OBJECT && only.array_depth == 0)
            && method.declaring_type.as_ref().is_some_and(|t| t.name != OBJECT)
    };
    members.methods.iter().chain(members.inherited_methods.iter()).any(own)
}
