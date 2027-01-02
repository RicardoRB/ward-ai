//! `generic-math-interface-implementation`: a class, struct or record that lists a generic math
//! interface (`INumber<T>`, `IAdditionOperators<T, U, V>`, `IParsable<T>`, ...) whose first type
//! argument is a type other than the type itself. Those interfaces have static abstract members that
//! only a constraint of the form `T : I<T>` reaches, so a type that names another type there
//! cannot be used through them. The interface must resolve in the library table, and a type
//! parameter of the declaration as the argument is left alone.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("generic-math-interface-implementation", (KINDS, &[FactKind::Shape], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "record_declaration"];

/// The library interfaces whose first type parameter is the implementing type itself.
const SELF_RECURRING: [&str; 29] = [
    "System.IParsable",
    "System.ISpanParsable",
    "System.IUtf8SpanParsable",
    "System.Numerics.IAdditionOperators",
    "System.Numerics.IAdditiveIdentity",
    "System.Numerics.IBinaryInteger",
    "System.Numerics.IBinaryNumber",
    "System.Numerics.IBitwiseOperators",
    "System.Numerics.IComparisonOperators",
    "System.Numerics.IDecrementOperators",
    "System.Numerics.IDivisionOperators",
    "System.Numerics.IEqualityOperators",
    "System.Numerics.IFloatingPoint",
    "System.Numerics.IFloatingPointIeee754",
    "System.Numerics.IIncrementOperators",
    "System.Numerics.IMinMaxValue",
    "System.Numerics.IModulusOperators",
    "System.Numerics.IMultiplicativeIdentity",
    "System.Numerics.IMultiplyOperators",
    "System.Numerics.INumber",
    "System.Numerics.INumberBase",
    "System.Numerics.IShiftOperators",
    "System.Numerics.ISignedNumber",
    "System.Numerics.ISubtractionOperators",
    "System.Numerics.IUnaryNegationOperators",
    "System.Numerics.IUnaryPlusOperators",
    "System.Numerics.IUnsignedNumber",
    "System.Numerics.IRootFunctions",
    "System.Numerics.IPowerFunctions",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .iter()
        .filter(|d| KINDS.contains(&d.node.kind.as_str()))
        .filter(|d| types.shape_of(&d.node.span).is_some_and(|shape| shape.supertypes.iter().any(|base| names_another_type(base, d))))
        .map(TypeDecl::name_span)
        .collect()
}

/// Whether `base` is a generic math interface whose self type is a known type other than `decl`.
fn names_another_type(base: &TypeRef, decl: &TypeDecl<'_>) -> bool {
    let Some(own) = base.arguments.first().filter(|_| SELF_RECURRING.contains(&base.name.as_str())) else { return false };
    let parameters = type_parameters(decl.node);
    let is_self = own.name.rsplit('.').next() == Some(decl.name.as_str()) && own.arguments.len() == parameters.len();
    !is_self && own.array_depth == 0 && !parameters.contains(&own.name)
}

fn type_parameters(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "type_parameter_list")
        .into_iter()
        .flat_map(|list| children(list, "type_parameter_declaration"))
        .map(|declared| text(child(declared, "type_parameter").unwrap_or(declared)))
        .collect()
}
