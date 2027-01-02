//! A value or field type that is known not to be serializable where a serializable one is needed:
//! a field of a `Serializable` class, a value stored in such a field or in an HTTP session, and an
//! object written to an object output. A type that is not fully known is let through.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::{field_names, holder_modifiers};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::members;
use crate::domain::checks::node_readers::field_members;
use crate::domain::checks::serialization::serializable_fields::implements_serializable;
use crate::domain::checks::finder_checks::{Hit, TypedFind, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "classDeclaration";
const EXPRESSION: &str = "expression";
const SERIALIZABLE: &str = "java.io.Serializable";
const CUSTOM_FORMS: [&str; 4] = ["writeObject", "readObject", "writeReplace", "readResolve"];
const SESSIONS: [&str; 2] = [
    "javax.servlet.http.HttpSession",
    "jakarta.servlet.http.HttpSession",
];
const STORES: [&str; 2] = ["setAttribute", "putValue"];
const OUTPUTS: [&str; 2] = ["java.io.ObjectOutputStream", "java.io.ObjectOutput"];
const WRITERS: [&str; 2] = ["java.io.Serializable", "java.io.Externalizable"];

/// What the field check reads: classes and field types, with their shapes and members.
#[must_use]
pub fn class_need() -> FactNeed {
    FactNeed::of(
        &[CLASS, "typeType"],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// What the value and write checks read: expressions, their calls, types, shapes and members.
#[must_use]
pub fn value_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[
            FactKind::Call,
            FactKind::Type,
            FactKind::Members,
            FactKind::Shape,
        ],
    )
}

fn serializable(span: &Span, types: &UnitTypeFacts) -> bool {
    types.type_of(span).is_some_and(|ty| ty.name == SERIALIZABLE)
        || types.members_of(span).is_some_and(|members| {
            members
                .ancestors
                .iter()
                .any(|ancestor| ancestor.name == SERIALIZABLE)
        })
}

/// An instance field of a `Serializable` class whose declared type is a concrete class, other than
/// `Object`, that is known not to be serializable, unless the class writes or reads its own form.
pub fn non_serializable_class() -> TypedHitFind {
    Box::new(|root, types| {
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == CLASS) {
            let class = visit.node;
            if !serializable(&class.span, types) || writes_own_form(class) {
                continue;
            }
            for (member, field) in field_members(class) {
                if is_instance_field(member) && field_not_serializable(field, types) {
                    hits.push(Hit::with(field.span, field_names(field).join(", ")));
                }
            }
        }
        hits
    })
}

fn field_not_serializable(field: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    field
        .children
        .iter()
        .find(|child| child.kind == "typeType")
        .is_some_and(|ty| {
            let concrete = types
                .shape_of(&ty.span)
                .is_some_and(|shape| shape.kind == TypeKind::Class && !shape.is_abstract);
            // `Object` has no ancestor, and says nothing of the value it holds; a supertype that
            // is not read may be serializable.
            let known = types
                .members_of(&ty.span)
                .is_some_and(|members| !members.ancestors.is_empty() && !members.unreadable_ancestor);
            let primitive = types.type_of(&ty.span).is_some_and(|found| found.primitive);
            concrete && known && !primitive && !serializable(&ty.span, types)
        })
}

fn writes_own_form(class: &SyntaxNode) -> bool {
    members::body(class)
        .map(members::members)
        .unwrap_or_default()
        .into_iter()
        .map(members::declaration_of)
        .filter(|d| d.kind == members::METHOD || d.kind == members::CONSTRUCTOR)
        .any(|d| CUSTOM_FORMS.contains(&crate::domain::checks::jnodes::name(d).as_str()))
}

fn is_instance_field(member: &SyntaxNode) -> bool {
    let modifiers = holder_modifiers(member);
    !modifiers.iter().any(|m| m == "static" || m == "transient")
}

/// A value that is known not to be serializable, stored in a non-transient field of a serializable
/// class (`session` false) or in an HTTP session (`session` true).
pub fn non_serializable_value(session: bool) -> TypedHitFind {
    Box::new(move |root, types| {
        if session {
            session_stores(root, types)
        } else {
            field_stores(root, types)
        }
    })
}

fn session_stores(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(root, &|kind| kind == EXPRESSION) {
        let Some(target) = types.call_target(&visit.node.span) else {
            continue;
        };
        let owner = target.declaring_type.as_ref().map_or("", |ty| ty.name.as_str());
        let arguments = call_arguments(visit.node);
        if SESSIONS.contains(&owner)
            && STORES.contains(&target.name.as_str())
            && arguments.len() == 2
            && not_serializable(&arguments[1].span, types)
        {
            hits.push(report(arguments[1], types));
        }
    }
    hits
}

fn field_stores(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(root, &|kind| kind == CLASS) {
        let class = visit.node;
        if !implements_serializable(class) {
            continue;
        }
        let fields = serialized_fields(class);
        for assignment in assignments(class) {
            let target = assignment_target(assignment);
            let field = target.strip_prefix("this.").unwrap_or(&target);
            let value = &assignment.children[2];
            if fields.contains(field) && not_serializable(&value.span, types) {
                hits.push(report(value, types));
            }
        }
    }
    hits
}

fn serialized_fields(class: &SyntaxNode) -> BTreeSet<String> {
    field_members(class)
        .into_iter()
        .filter(|(member, _)| is_instance_field(member))
        .flat_map(|(_, field)| field_names(field))
        .collect()
}

fn report(value: &SyntaxNode, types: &UnitTypeFacts) -> Hit {
    let name = types
        .type_of(&value.span)
        .map(|ty| ty.name.clone())
        .unwrap_or_default();
    Hit::with(value.span, name)
}

fn not_serializable(span: &Span, types: &UnitTypeFacts) -> bool {
    let (Some(ty), Some(members), Some(shape)) = (
        types.type_of(span),
        types.members_of(span),
        types.shape_of(span),
    ) else {
        return false;
    };
    ty.array_depth == 0
        && !ty.primitive
        && shape.kind == TypeKind::Class
        && !shape.is_abstract
        && !members.ancestors.is_empty()
        && !members.unreadable_ancestor
        && ty.name != SERIALIZABLE
        && members
            .ancestors
            .iter()
            .all(|ancestor| ancestor.name != SERIALIZABLE)
}

/// `out.writeObject(value)` on an object output when the type of the value is a final class with
/// no `Serializable` or `Externalizable` supertype: the write always fails.
pub fn non_serializable_write() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .map(|visit| visit.node)
            .filter(|call| is_write(call, types))
            .filter(|call| {
                call_arguments(call)
                    .first()
                    .is_some_and(|arg| unserializable(arg, types))
            })
            .map(|call| call.span)
            .collect()
    })
}

fn is_write(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_some_and(|target| {
        target.name == "writeObject"
            && target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| OUTPUTS.contains(&owner.name.as_str()))
    })
}

fn unserializable(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let span = &argument.span;
    let final_class = types.shape_of(span).is_some_and(|shape| {
        (shape.kind == TypeKind::Class || shape.kind == TypeKind::Record) && shape.is_final
    });
    final_class
        && types
            .type_of(span)
            .is_some_and(|ty| ty.array_depth == 0 && !ty.primitive)
            && types.members_of(span).is_some_and(|members| {
                members
                    .ancestors
                    .iter()
                    .all(|ancestor| !WRITERS.contains(&ancestor.name.as_str()))
            })
}
