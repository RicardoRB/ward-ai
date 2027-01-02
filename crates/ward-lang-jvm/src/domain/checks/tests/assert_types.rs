//! Assertions whose two operands can never be equal because of their types: `assertSame` and
//! `assertEquals` of JUnit, and the `isEqualTo` and `contains` of Truth. The facts must give both
//! types completely, otherwise nothing is reported.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::finder_checks::TypedFind;
use crate::domain::checks::type_compat::{boxed_component, castable, expressions, only_component, receiver_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeComponent, UnitTypeFacts};
use ward_analysis_engine::domain::rule::FactNeed;

const OBJECT: &str = "java.lang.Object";
const ITERABLE: &str = "java.lang.Iterable";

/// What the assertion checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &["expression"],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// The component of the value of an expression; a primitive stands for its box. Arrays are left out.
fn value_of(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeComponent> {
    let ty = types.type_of(&node.span).filter(|t| t.array_depth == 0)?;
    if ty.primitive {
        return boxed_component(ty);
    }
    let found = TypeComponent {
        ty: Some(ty.clone()),
        shape: types.shape_of(&node.span).cloned(),
        members: types.members_of(&node.span).cloned(),
    };
    found.known().then_some(found)
}

/// Whether two values of these types can never be equal.
fn never_equal(left: &TypeComponent, right: &TypeComponent) -> bool {
    left.known() && right.known() && !castable(left, right)
}

/// The finder of a call of `names` declared by one of `types` whose last two parameters are `Object`
/// and whose two arguments there are values of types that are never equal.
pub fn incompatible_arguments(declaring: BTreeSet<String>, names: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, facts| {
        expressions(root)
            .into_iter()
            .filter(|call| {
                facts.call_target(&call.span).is_some_and(|target| {
                    names.contains(&target.name)
                        && target.declaring_type.as_ref().is_some_and(|d| declaring.contains(&d.name))
                        && target.parameters.len() >= 2
                        && target.parameters[target.parameters.len() - 2..].iter().all(|p| p.name == OBJECT && !p.primitive)
                        && differ(call, target.parameters.len(), facts)
                })
            })
            .map(|call| call.span)
            .collect()
    })
}

fn differ(call: &SyntaxNode, parameters: usize, types: &UnitTypeFacts) -> bool {
    let arguments = call_arguments(call);
    if arguments.len() != parameters {
        return false;
    }
    let (Some(left), Some(right)) = (
        value_of(arguments[parameters - 2], types),
        value_of(arguments[parameters - 1], types),
    ) else {
        return false;
    };
    never_equal(&left, &right)
}

/// The finder of Truth assertions `assertThat(subject).name(argument)` of `subjects`: with
/// `equality` names the argument is compared with the subject, with `element` names with an element
/// of the subject.
pub fn truth_incompatible(subjects: BTreeSet<String>, equality: BTreeSet<String>, element: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| {
                let Some(target) = types.call_target(&call.span) else { return false };
                let named = |names: &BTreeSet<String>| names.contains(&target.name);
                let declared = target.declaring_type.as_ref().is_some_and(|d| subjects.contains(&d.name));
                let arguments = call_arguments(call);
                let (Some(subject), [argument]) = (subject_of(call, types), arguments.as_slice()) else {
                    return false;
                };
                declared && (named(&equality) && compared(subject, argument, types, false) || named(&element) && compared(subject, argument, types, true))
            })
            .map(|call| call.span)
            .collect()
    })
}

/// The argument of the `assertThat(...)` call that the assertion is made on.
fn subject_of<'a>(call: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<&'a SyntaxNode> {
    let inner = receiver_of(call)?;
    let target = types.call_target(&inner.span)?;
    let arguments = call_arguments(inner);
    (target.name == "assertThat" && arguments.len() == 1).then(|| arguments[0])
}

fn compared(subject: &SyntaxNode, argument: &SyntaxNode, types: &UnitTypeFacts, element: bool) -> bool {
    let Some(given) = value_of(argument, types) else { return false };
    let held = if element {
        let iterable = types.type_of(&subject.span).is_some_and(|t| t.name == ITERABLE)
            || types.members_of(&subject.span).is_some_and(|m| m.ancestors.iter().any(|a| a.name == ITERABLE));
        only_component(subject, types).filter(|_| iterable)
    } else {
        value_of(subject, types)
    };
    held.is_some_and(|held| never_equal(&held, &given))
}
