//! What the type-compatibility checks share: the facts about an expression that tell whether a
//! value of one type can ever equal, or be cast to, another, and the checks of a call whose
//! argument can never match an element of the collection it is looked up in.
use super::asserted_false::asserted_false;
use crate::domain::checks::calls::call_match::call_arguments;
use super::finder_checks::{Hit, TypedFind, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, TypeComponent, TypeKind, TypeRef, TypeShape, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

pub(super) const EXPRESSION: &str = "expression";
const JAVA_UTIL: &str = "java.util.";
const LIST: &str = "java.util.List";
const OBJECT: &str = "java.lang.Object";

const BOX_ANCESTORS: [&str; 6] = [
    "java.lang.Number",
    OBJECT,
    "java.lang.Comparable",
    "java.io.Serializable",
    "java.lang.constant.Constable",
    "java.lang.constant.ConstantDesc",
];

const BOXES: [(&str, &str); 6] = [
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("short", "java.lang.Short"),
    ("byte", "java.lang.Byte"),
    ("double", "java.lang.Double"),
    ("float", "java.lang.Float"),
];

/// Every expression of a tree.
pub(super) fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

/// The receiver of a call written `receiver.method(...)`.
pub(super) fn receiver_of(call: &SyntaxNode) -> Option<&SyntaxNode> {
    call.children
        .first()
        .filter(|part| part.kind == EXPRESSION)
        .filter(|_| call.children.iter().any(|part| part.kind == "methodCall"))
}

/// The only argument of a call, none when it has no or several.
pub(super) fn only_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    match call_arguments(call).as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

/// The name of the method a call invokes.
pub(super) fn invoked_name(call: &SyntaxNode) -> String {
    call.children
        .iter()
        .find(|part| part.kind == "methodCall")
        .and_then(|invoked| invoked.children.iter().find(|c| c.kind == "identifier"))
        .map(ward_analysis_engine::domain::check::text)
        .unwrap_or_default()
}

/// A class that nothing can extend: final, an enum or a record.
pub(super) fn is_final_class(shape: &TypeShape) -> bool {
    shape.kind != TypeKind::Interface
        && (shape.is_final || matches!(shape.kind, TypeKind::Enum | TypeKind::Record))
}

fn interface_like(shape: &TypeShape) -> bool {
    matches!(shape.kind, TypeKind::Interface | TypeKind::Annotation)
}

fn extends(component: &TypeComponent, other: &TypeRef) -> bool {
    component
        .members
        .as_ref()
        .is_some_and(|m| m.ancestors.iter().any(|a| a.name == other.name))
}

/// Whether a value of the type `from` can be cast to `to`, going by what is known of both.
pub(super) fn castable(from: &TypeComponent, to: &TypeComponent) -> bool {
    let (Some(source), Some(target)) = (&from.ty, &to.ty) else {
        return true;
    };
    let (Some(one), Some(other)) = (&from.shape, &to.shape) else {
        return true;
    };
    source.name == target.name
        || extends(from, target)
        || extends(to, source)
        || (interface_like(one) && interface_like(other))
        || (interface_like(one) && !final_shape(other))
        || (interface_like(other) && !final_shape(one))
}

fn final_shape(shape: &TypeShape) -> bool {
    shape.is_final || matches!(shape.kind, TypeKind::Enum | TypeKind::Record)
}

/// The only type argument of the type of `expression`, as a component with its facts.
pub(super) fn only_component(
    expression: &SyntaxNode,
    types: &UnitTypeFacts,
) -> Option<TypeComponent> {
    types
        .members_of(&expression.span)
        .map(|members| &members.components)
        .filter(|components| components.len() == 1)
        .map(|components| components[0].clone())
        .filter(TypeComponent::known)
}

/// What `equals-on-unrelated-types` reads.
#[must_use]
pub fn equals_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Shape, FactKind::Members])
}

/// `a.equals(b)` where both are different final classes that no `equals` of `a` can hold equal,
/// unless a test asserts it to be false.
pub fn equals_on_unrelated_types() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| !asserted_false(visit))
            .map(|visit| visit.node)
            .filter_map(|call| {
                let receiver = receiver_of(call)?;
                let argument = only_argument(call)?;
                if invoked_name(call) != "equals" {
                    return None;
                }
                unrelated_finals(call, receiver, argument, types)
            })
            .collect()
    })
}

fn final_type(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeRef> {
    let ty = types.type_of(&node.span).filter(|t| !t.primitive)?;
    let shape = types.shape_of(&node.span)?;
    (shape.is_final || matches!(shape.kind, TypeKind::Enum | TypeKind::Record)).then(|| ty.clone())
}

fn unrelated_finals(
    call: &SyntaxNode,
    receiver: &SyntaxNode,
    argument: &SyntaxNode,
    types: &UnitTypeFacts,
) -> Option<Hit> {
    let (left, right) = (final_type(receiver, types)?, final_type(argument, types)?);
    if accepted(receiver, argument, types) {
        return None;
    }
    // Type arguments are erased: `Class<Void>` can equal a `Class<?>`.
    (left.name != right.name || left.array_depth != right.array_depth).then(|| Hit::with(call.span, format!("{} and {}", left.display(), right.display())))
}

/// Whether the `equals(Object)` that the receiver runs tests for the type of the argument, or a
/// type above it, and does not ask for the same class.
fn accepted(receiver: &SyntaxNode, argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(members) = types.members_of(&receiver.span) else {
        return false;
    };
    let body = members
        .methods
        .iter()
        .chain(members.inherited_methods.iter())
        .find(|method| method.name == "equals" && method.parameters.len() == 1 && method.body.equals.is_some())
        .and_then(|method| method.body.equals.as_ref());
    let Some(body) = body.filter(|body| !body.compares_class && !body.identity) else {
        return false;
    };
    let own = types.type_of(&argument.span).map(|t| t.name.clone());
    let above = types.members_of(&argument.span).into_iter().flat_map(|m| m.ancestors.iter().map(|a| a.name.clone()));
    own.into_iter()
        .chain(above)
        .any(|name| body.accepts.iter().any(|accepted| names_same(accepted, &name)))
}

/// Whether the accepted type is the class `name`; a type that did not resolve is matched by its
/// simple name.
fn names_same(accepted: &str, name: &str) -> bool {
    match accepted.strip_prefix('?') {
        Some(simple) => name.rsplit(['.', '$']).next() == Some(simple),
        None => accepted.replace('$', ".") == name.replace('$', "."),
    }
}

/// What `unrelated-argument`, `incompatible-argument-type` and the lookups read.
#[must_use]
pub fn lookup_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// Whether `argument` can never be equal to a value of the `element` type.
pub(super) fn excludes(element: &TypeRef, argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(ty) = types.type_of(&argument.span) else {
        return false;
    };
    if ty.array_depth > 0 || !element.name.contains('.') {
        return false;
    }
    if ty.primitive {
        return boxed_excludes(ty, element);
    }
    let final_class = types.shape_of(&argument.span).is_some_and(is_final_class);
    let above = types.members_of(&argument.span).map(|members| {
        members
            .ancestors
            .iter()
            .map(|a| a.name.as_str())
            .collect::<BTreeSet<_>>()
    });
    final_class
        && element.name != ty.name
        && above.is_some_and(|names| !names.contains(element.name.as_str()))
}

fn boxed_excludes(primitive: &TypeRef, element: &TypeRef) -> bool {
    BOXES
        .iter()
        .find(|(name, _)| *name == primitive.name)
        .is_some_and(|(_, boxed)| {
            *boxed != element.name && !BOX_ANCESTORS.contains(&element.name.as_str())
        })
}

fn asked(method: &str, receiver: &TypeRef) -> bool {
    match receiver.arguments.len() {
        2 => matches!(method, "get" | "containsKey" | "remove"),
        1 => matches!(method, "contains" | "remove" | "indexOf" | "lastIndexOf"),
        _ => false,
    }
}

fn removes_by_index(
    method: &str,
    receiver: (&SyntaxNode, &TypeRef),
    argument: &SyntaxNode,
    types: &UnitTypeFacts,
) -> bool {
    let index = types
        .type_of(&argument.span)
        .is_some_and(|t| t.primitive && matches!(t.name.as_str(), "int" | "short" | "byte"));
    method == "remove"
        && index
        && (receiver.1.name == LIST
            || types.members_of(&receiver.0.span).is_none_or(|members| {
                members.ancestors.iter().any(|a| a.name == LIST)
            }))
}

/// A `contains`, `get`, `indexOf`, ... call whose argument can never equal an element or key.
pub fn unrelated_argument() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| unrelated(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn unrelated(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(receiver), Some(argument)) = (receiver_of(call), only_argument(call)) else {
        return false;
    };
    let Some(held) = types
        .type_of(&receiver.span)
        .filter(|t| t.name.starts_with(JAVA_UTIL))
    else {
        return false;
    };
    let method = invoked_name(call);
    asked(&method, held)
        && !removes_by_index(&method, (receiver, held), argument, types)
        && excludes(&held.arguments[0], argument, types)
}

/// `receiver.method(argument)` where the parameter is bound to a type argument of the receiver and
/// the argument can never be one.
pub fn incompatible_argument_type() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .flat_map(|call| incompatible_arguments(call, types))
            .collect()
    })
}

fn incompatible_arguments(call: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Hit> {
    let (Some(target), Some(receiver)) = (types.call_target(&call.span), receiver_of(call)) else {
        return Vec::new();
    };
    let Some(held) = types.type_of(&receiver.span) else {
        return Vec::new();
    };
    let arguments = call_arguments(call);
    if arguments.len() != target.parameters.len() {
        return Vec::new();
    }
    arguments
        .into_iter()
        .zip(&target.compatible_with)
        .filter_map(|(argument, bound)| {
            let slot = target.declaring_type_parameters.iter().position(|p| p == bound)?;
            let expected = held.arguments.get(slot).filter(|_| !bound.is_empty())?;
            excludes(expected, argument, types)
                .then(|| Hit::with(argument.span, expected.name.clone()))
        })
        .collect()
}

const FINAL_TYPES: [&str; 9] = [
    "java.lang.String",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];

/// What `collection-type-mismatch` reads.
#[must_use]
pub fn mismatch_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

/// `collection.contains(x)` and the like where `x` and the element are different final types.
pub fn collection_type_mismatch() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| mismatch(call, types))
            .collect()
    })
}

fn mismatch(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<Hit> {
    let target = types.call_target(&call.span)?;
    let argument = only_argument(call)?;
    let receiver = call.children.first()?;
    if !matches!(target.parameters.as_slice(), [only] if only.name == OBJECT) {
        return None;
    }
    let element = looked_up_element(receiver, &target.name, types)?;
    let given = boxed_name(types.type_of(&argument.span)?);
    let both_final = |name: &str, depth: usize| FINAL_TYPES.contains(&name) && depth == 0;
    (both_final(&element.name, element.array_depth) && both_final(given, 0) && element.name != given)
        .then(|| Hit::with(call.span, format!("{given} in {}", element.name)))
}

/// The class an argument is boxed to, or the written name of any other type (an array keeps a
/// name no final type has, so it is never both final).
fn boxed_name(ty: &TypeRef) -> &str {
    if ty.array_depth > 0 {
        return "";
    }
    BOXES.iter().find(|(primitive, _)| *primitive == ty.name).map_or(ty.name.as_str(), |(_, boxed)| *boxed)
}

fn looked_up_element(receiver: &SyntaxNode, method: &str, types: &UnitTypeFacts) -> Option<TypeRef> {
    let held = types.type_of(&receiver.span);
    let is = |name: &str| {
        types
            .members_of(&receiver.span)
            .is_some_and(|m| m.ancestors.iter().any(|a| a.name == name))
            || held.is_some_and(|t| t.name == name)
    };
    let applies = (is("java.util.Map")
        && matches!(method, "containsKey" | "get" | "getOrDefault" | "remove"))
        || (is("java.util.Collection")
            && matches!(
                method,
                "contains"
                    | "remove"
                    | "removeFirstOccurrence"
                    | "removeLastOccurrence"
                    | "indexOf"
                    | "lastIndexOf"
            ));
    held.filter(|_| applies)?.arguments.first().cloned()
}

/// The box of a primitive, as a final class with the ancestors every box has; none for a type that
/// is no primitive.
pub(super) fn boxed_component(primitive: &TypeRef) -> Option<TypeComponent> {
    let (_, boxed) = BOXES.iter().find(|(name, _)| *name == primitive.name)?;
    let named = |name: &str| TypeRef { name: name.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false };
    Some(TypeComponent {
        ty: Some(named(boxed)),
        shape: Some(TypeShape {
            kind: TypeKind::Class,
            is_abstract: false,
            is_final: true,
            is_sealed: false,
            supertypes: Vec::new(),
        }),
        members: Some(ward_analysis_api::domain::types::TypeMembers {
            ancestors: BOX_ANCESTORS.iter().map(|name| named(name)).collect(),
            ..ward_analysis_api::domain::types::TypeMembers::default()
        }),
    })
}
