//! `incompatible-argument`: a collection or `Arrays.fill` call whose argument can never match the
//! element type another operand of the call declares.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::finder_checks::TypedFind;
use crate::domain::checks::type_compat::{EXPRESSION, expressions};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::FactNeed;

const OBJECT: &str = "java.lang.Object";
const NUMBER: &str = "java.lang.Number";
const BOX_SUPERTYPES: [&str; 3] = [OBJECT, "java.lang.Comparable", "java.io.Serializable"];
const NUMERIC_BOXES: [&str; 6] = [
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];
const BOXES: [(&str, &str); 8] = [
    ("byte", "java.lang.Byte"),
    ("short", "java.lang.Short"),
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("float", "java.lang.Float"),
    ("double", "java.lang.Double"),
    ("char", "java.lang.Character"),
    ("boolean", "java.lang.Boolean"),
];

/// One method of an `incompatible-argument` rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The method name.
    pub name: String,
    /// The number of arguments it takes.
    pub arity: usize,
    /// Whether the expected type is a type argument of the receiver, else the element of an array
    /// argument.
    pub from_receiver: bool,
    /// The index of the type argument or array argument.
    pub source: usize,
    /// The index of the argument that must fit.
    pub value: usize,
    /// The only declaring types the entry applies to, any when empty.
    pub only: BTreeSet<String>,
}

impl Entry {
    /// Reads `name/arity:source:value`, a source being `r0` (receiver) or `a0` (argument).
    #[must_use]
    pub fn parse(written: &str, only: BTreeSet<String>) -> Option<Self> {
        let mut parts = written.split(['/', ':']);
        let name = parts.next()?.to_owned();
        let arity = parts.next()?.parse().ok()?;
        let source = parts.next()?;
        let value = parts.next()?.parse().ok()?;
        Some(Self {
            name,
            arity,
            from_receiver: source.starts_with('r'),
            source: source.get(1..)?.parse().ok()?,
            value,
            only,
        })
    }
}

/// What `incompatible-argument` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// The finder of `incompatible-argument` over the declaring types and entries of a rule.
pub fn incompatible_argument(declaring: BTreeSet<String>, entries: Vec<Entry>) -> TypedFind {
    Box::new(move |root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| incompatible(call, &declaring, &entries, types))
            .map(|call| call.span)
            .collect()
    })
}

fn incompatible(
    call: &SyntaxNode,
    declaring: &BTreeSet<String>,
    entries: &[Entry],
    types: &UnitTypeFacts,
) -> bool {
    let Some(target) = types.call_target(&call.span) else {
        return false;
    };
    let Some(owner) = target.declaring_type.as_ref().map(|t| &t.name) else {
        return false;
    };
    if !declaring.contains(owner) {
        return false;
    }
    let arguments = call_arguments(call);
    entries
        .iter()
        .filter(|e| e.name == target.name && e.arity == arguments.len())
        .filter(|e| e.only.is_empty() || e.only.contains(owner))
        .any(|entry| entry_incompatible(entry, call, &arguments, types))
}

fn entry_incompatible(
    entry: &Entry,
    call: &SyntaxNode,
    arguments: &[&SyntaxNode],
    types: &UnitTypeFacts,
) -> bool {
    let (Some(expected), Some(value)) = (
        expected(entry, call, arguments, types),
        arguments.get(entry.value),
    ) else {
        return false;
    };
    expected.name != OBJECT && excludes(&expected, value, types)
}

fn expected(
    entry: &Entry,
    call: &SyntaxNode,
    arguments: &[&SyntaxNode],
    types: &UnitTypeFacts,
) -> Option<TypeRef> {
    if entry.from_receiver {
        return types
            .type_of(&call.children.first()?.span)
            .and_then(|receiver| receiver.arguments.get(entry.source))
            .filter(|argument| argument.array_depth == 0)
            .cloned();
    }
    let array = types
        .type_of(&arguments.get(entry.source)?.span)
        .filter(|a| a.array_depth == 1 && !a.primitive)?;
    Some(TypeRef {
        name: array.name.clone(),
        arguments: array.arguments.clone(),
        array_depth: 0,
        primitive: false,
    })
}

fn excludes(expected: &TypeRef, value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(ty) = types.type_of(&value.span).filter(|t| t.array_depth == 0) else {
        return false;
    };
    if ty.primitive {
        let boxed = BOXES.iter().find(|(p, _)| *p == ty.name).map(|(_, b)| *b);
        return !box_compatible(boxed, &expected.name);
    }
    let final_class = types
        .shape_of(&value.span)
        .is_some_and(|shape| shape.is_final);
    final_class
        && expected.name != ty.name
        && types
            .members_of(&value.span)
            .is_some_and(|m| m.ancestors.iter().all(|a| a.name != expected.name))
}

fn box_compatible(boxed: Option<&str>, expected: &str) -> bool {
    boxed.is_none_or(|b| {
        b == expected
            || BOX_SUPERTYPES.contains(&expected)
            || (expected == NUMBER && NUMERIC_BOXES.contains(&b))
    })
}
