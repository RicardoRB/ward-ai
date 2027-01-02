//! Checks of casts and class tests the types make impossible or unchecked: `toArray` of a
//! collection into an unrelated array, a downcast no `instanceof` confirms, `Class.isInstance`
//! with a type that cannot match, and sorted collections of types that are not comparable.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::casts::cast_proofs::proven;
use crate::domain::checks::jnodes::{holder_modifiers, kids, members_of, methods_of, name, parameter_types, simple_name};
use crate::domain::checks::finder_checks::{Hit, TypedFind, TypedHitFind, all_descendants};
use crate::domain::checks::type_compat::{EXPRESSION, castable, expressions, only_argument, only_component, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, TypeKind, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASS: &str = "java.lang.Class";
const COLLECTION: &str = "java.util.Collection";
const OBJECT: &str = "java.lang.Object";
const CAST_PARTS: usize = 4;
const CLASS_NODE: &str = "classDeclaration";
const CREATOR: &str = "creator";

/// What `array-argument-cast` reads.
#[must_use]
pub fn array_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members, FactKind::Shape],
    )
}

/// `collection.toArray(new T[0])` where `T` can never hold an element of the collection.
pub fn array_argument_cast() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| is_to_array(call, types) && impossible(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn is_to_array(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_some_and(|t| {
        t.name == "toArray"
            && matches!(t.parameters.as_slice(), [only] if only.array_depth == 1)
            && !t.type_parameters.is_empty()
    })
}

fn impossible(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(argument), Some(receiver)) = (call_arguments(call).first().copied(), call.children.first())
    else {
        return false;
    };
    if receiver.kind != EXPRESSION {
        return false;
    }
    let (Some(element), Some(component)) = (
        collection_element(receiver, types),
        only_component(argument, types),
    ) else {
        return false;
    };
    !castable(&component, &element)
}

fn collection_element(
    receiver: &SyntaxNode,
    types: &UnitTypeFacts,
) -> Option<ward_analysis_api::domain::types::TypeComponent> {
    let held = types
        .type_of(&receiver.span)
        .filter(|t| t.name.starts_with("java.util.") && t.array_depth == 0)?;
    let collection = types
        .members_of(&receiver.span)
        .is_some_and(|m| m.ancestors.iter().any(|a| a.name == COLLECTION))
        || held.name == COLLECTION;
    collection
        .then(|| only_component(receiver, types))
        .flatten()
}

/// The accessors of a box and the box whose `valueOf` gives the value back.
const UNBOXINGS: [(&str, &str); 8] = [
    ("booleanValue", "java.lang.Boolean"),
    ("byteValue", "java.lang.Byte"),
    ("charValue", "java.lang.Character"),
    ("shortValue", "java.lang.Short"),
    ("intValue", "java.lang.Integer"),
    ("longValue", "java.lang.Long"),
    ("floatValue", "java.lang.Float"),
    ("doubleValue", "java.lang.Double"),
];

/// What `reboxed-value` reads.
#[must_use]
pub fn reboxed_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// `Boolean.valueOf(box.booleanValue())` where `box` is itself a `Boolean`, and likewise for the
/// other boxes: the value of another class, or of an unknown one, is no box to use again.
pub fn reboxed_value() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| reboxes(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn reboxes(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(boxed), Some(inner)) = (receiver_of(call), only_argument(call)) else {
        return false;
    };
    let Some(value) = receiver_of(inner).filter(|_| invoked_name(call) == "valueOf") else {
        return false;
    };
    let accessor = invoked_name(inner);
    call_arguments(inner).is_empty()
        && UNBOXINGS.iter().any(|(name, class)| {
            accessor == *name
                && class.rsplit('.').next() == Some(text(boxed).trim_start_matches("java.lang."))
                && types.type_of(&value.span).is_some_and(|t| t.name == *class)
        })
}

/// What `unconfirmed-cast` reads.
#[must_use]
pub fn unconfirmed_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, "typeType", "classDeclaration"],
        &[FactKind::Type, FactKind::Members, FactKind::Shape, FactKind::Call],
    )
}

fn word(operand: &str) -> bool {
    !operand.is_empty() && operand.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn call_text(operand: &str) -> bool {
    operand.ends_with(')')
        && operand
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.()[]<>,\"".contains(c))
}

/// `(Sub) variable` or, with `call_result`, `(Sub) call()` where the method never tests the
/// operand and nothing around the cast proves its type.
pub fn unconfirmed_cast(call_result: bool) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                let node = visit.node;
                node.children.len() == CAST_PARTS
                    && node.children[1].kind == "typeType"
                    && operand_fits(&text(&node.children[3]), call_result)
                    && downcast(node, types)
                    && !is_only_subclass(node, &visit.ancestors, root)
                    && !proven(node, &visit.ancestors, types)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// `(Sub) this` in an abstract class that `Sub` alone extends: every object of the class is a `Sub`.
/// shortcut: reads the subclasses of this file only, use project facts once they list subclasses.
fn is_only_subclass(cast: &SyntaxNode, ancestors: &[&SyntaxNode], root: &SyntaxNode) -> bool {
    let Some(at) = ancestors.iter().rposition(|a| matches!(a.kind.as_str(), CLASS_NODE | CREATOR | "enumDeclaration")) else {
        return false;
    };
    let class = ancestors[at];
    // The modifiers of a nested class stand one level further out than those of a top-level one.
    let is_abstract = ancestors[at.saturating_sub(2)..at].iter().any(|holder| holder_modifiers(holder).iter().any(|m| m == "abstract"));
    if text(&cast.children[3]) != "this" || class.kind != CLASS_NODE || !is_abstract {
        return false;
    }
    let own = name(class);
    let mut below = all_descendants(root).into_iter().filter(|node| subclass_of(node, &own));
    below.next().is_some_and(|only| only.kind == CLASS_NODE && name(only) == text(&cast.children[1]))
        && below.next().is_none()
}

/// A class that extends `own`, or `new own() { .. }`.
fn subclass_of(node: &SyntaxNode, own: &str) -> bool {
    match node.kind.as_str() {
        CLASS_NODE => node
            .children
            .windows(2)
            .any(|pair| pair[0].kind == "'extends'" && simple_name(text(&pair[1]).split('<').next().unwrap_or_default()) == own),
        CREATOR => node.child("createdName").is_some_and(|created| simple_name(text(created).split('<').next().unwrap_or_default()) == own),
        _ => false,
    }
}

fn operand_fits(operand: &str, call_result: bool) -> bool {
    if call_result {
        call_text(operand)
    } else {
        word(operand)
    }
}

fn downcast(cast: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let from = types.type_of(&cast.children[3].span);
    let above = types.members_of(&cast.span);
    matches!((from, above), (Some(from), Some(above))
        if from.array_depth == 0 && above.ancestors.iter().any(|a| a.name == from.name))
}

fn is_class_call(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_some_and(|target| {
        target.declaring_type.as_ref().is_some_and(|t| t.name == CLASS)
            && target.name == "isInstance"
            && call_arguments(call).len() == 1
    })
}

/// What `is-instance-of-class` reads.
#[must_use]
pub fn instance_class_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// `type.isInstance(other)` where `other` is itself a `Class`.
pub fn is_instance_of_class() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| is_class_call(call, types))
            .filter(|call| {
                call_arguments(call).first().is_some_and(|argument| {
                    types
                        .type_of(&argument.span)
                        .is_some_and(|t| t.name == CLASS && t.array_depth == 0)
                })
            })
            .map(|call| call.span)
            .collect()
    })
}

/// What `is-instance-incompatible-type` reads.
#[must_use]
pub fn instance_incompatible_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// `Class<E>.isInstance(x)` where `x` is a final class that is not an `E`.
pub fn is_instance_incompatible() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| incompatible_instance(call, types))
            .collect()
    })
}

fn incompatible_instance(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<Hit> {
    if !is_class_call(call, types) {
        return None;
    }
    let argument = call_arguments(call).first().copied()?;
    let expected = receiver_of(call)
        .and_then(|receiver| types.type_of(&receiver.span))
        .filter(|t| t.arguments.len() == 1)
        .map(|t| &t.arguments[0])
        .filter(|a| a.array_depth == 0 && a.name.contains('.'))?;
    let actual = types.type_of(&argument.span).filter(|t| t.array_depth == 0)?;
    let final_class = types
        .shape_of(&argument.span)
        .is_some_and(|shape| shape.kind == TypeKind::Class && shape.is_final);
    let members = types.members_of(&argument.span)?;
    (final_class
        && actual.name != expected.name
        && members.ancestors.iter().all(|a| a.name != expected.name))
        .then(|| Hit::with_limit(call.span, actual.name.clone(), expected.name.clone()))
}

const SORTED: [&str; 4] = ["TreeSet", "TreeMap", "ConcurrentSkipListSet", "ConcurrentSkipListMap"];
const NOT_COMPARABLE: [&str; 13] = [
    OBJECT,
    "java.lang.StringBuilder",
    "java.lang.StringBuffer",
    "java.lang.Thread",
    "java.lang.Runnable",
    "java.lang.Class",
    "java.util.List",
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.Map",
    "java.util.HashMap",
    "java.util.Set",
    "java.util.HashSet",
];

/// What `incomparable-element` reads.
#[must_use]
pub fn incomparable_need() -> FactNeed {
    FactNeed::of(&["typeType"], &[FactKind::Type])
}

/// `new TreeSet<E>()` without a comparator where `E` is not comparable.
pub fn incomparable_element() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "creator")
            .into_iter()
            .filter_map(|visit| {
                let element = sorted_element(visit.node, types)?;
                Some(Hit::with(visit.node.span, element.name.clone()))
            })
            .collect()
    })
}

fn sorted_element<'a>(creator: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a TypeRef> {
    let created = creator.child("createdName").and_then(|c| c.child("identifier")).map(text)?;
    let empty = creator.child("classCreatorRest")
        .and_then(|rest| rest.child("arguments"))
        .is_some_and(|arguments| arguments.child("expressionList").is_none());
    if !SORTED.contains(&created.as_str()) || !empty {
        return None;
    }
    all_descendants(creator)
        .into_iter()
        .find(|node| node.kind == "typeType")
        .and_then(|ty| types.type_of(&ty.span))
        .filter(|t| t.array_depth == 0 && NOT_COMPARABLE.contains(&t.name.as_str()))
}

/// Where a hashed collection is written for `unhashable-key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// `new HashSet<K>()`.
    Creation,
    /// A field, parameter or return type `Set<K>`.
    Signature,
}

impl Use {
    /// The use written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "creation" => Some(Self::Creation),
            "signature" => Some(Self::Signature),
            _ => None,
        }
    }
}

const HASHED: [&str; 7] = [
    "HashSet",
    "HashMap",
    "Hashtable",
    "LinkedHashSet",
    "LinkedHashMap",
    "WeakHashMap",
    "ConcurrentHashMap",
];
const SIGNATURE_TYPES: [&str; 7] = [
    "HashSet",
    "HashMap",
    "Hashtable",
    "LinkedHashSet",
    "LinkedHashMap",
    "Set",
    "Map",
];
const SIGNATURE_PARENTS: [&str; 3] = ["fieldDeclaration", "formalParameter", "typeTypeOrVoid"];

/// What `unhashable-key` reads.
#[must_use]
pub fn unhashable_need() -> FactNeed {
    FactNeed::of(&["typeType"], &[FactKind::Members])
}

/// A hashed collection whose key class defines `equals` but not `hashCode`.
pub fn unhashable_key(usage: Use) -> TypedFind {
    Box::new(move |root, types| {
        let mut found = Vec::new();
        walk(root, None, usage, types, &mut found);
        found
    })
}

fn walk(
    node: &SyntaxNode,
    parent: Option<&SyntaxNode>,
    usage: Use,
    types: &UnitTypeFacts,
    out: &mut Vec<ward_analysis_api::domain::ir::Span>,
) {
    let key = collection(node, parent, usage).and_then(key_type);
    if let Some(key) = key.filter(|k| types.members_of(&k.span).is_some_and(unhashable)) {
        out.push(key.span);
    }
    for child in &node.children {
        walk(child, Some(node), usage, types, out);
    }
}

fn named(node: &SyntaxNode, names: &[&str]) -> bool {
    let written = text(node);
    let raw = written.split('<').next().unwrap_or_default();
    names.contains(&raw.rsplit('.').next().unwrap_or_default())
}

fn collection<'a>(
    node: &'a SyntaxNode,
    parent: Option<&SyntaxNode>,
    usage: Use,
) -> Option<&'a SyntaxNode> {
    match usage {
        Use::Creation => (node.kind == "createdName" && named(node, &HASHED)).then_some(node),
        Use::Signature => parent
            .filter(|p| node.kind == "typeType" && SIGNATURE_PARENTS.contains(&p.kind.as_str()))
            .and_then(|_| {
                kids(node, "classOrInterfaceType")
                    .into_iter()
                    .find(|child| named(child, &SIGNATURE_TYPES))
            }),
    }
}

fn key_type(collection: &SyntaxNode) -> Option<&SyntaxNode> {
    let arguments = all_descendants(collection)
        .into_iter()
        .find(|n| n.kind == "typeArguments")?;
    let first = arguments.child("typeArgument")?;
    first.child("typeType")
}

fn unhashable(members: &TypeMembers) -> bool {
    let equals = |m: &ward_analysis_api::domain::types::CallTarget| {
        m.name == "equals"
            && matches!(m.parameters.as_slice(), [only] if only.name == OBJECT)
    };
    let hash_code = |m: &ward_analysis_api::domain::types::CallTarget| {
        m.name == "hashCode" && m.parameters.is_empty()
    };
    members.methods.iter().any(equals)
        && !members.methods.iter().any(hash_code)
        && !members.inherited_methods.iter().any(|m| {
            hash_code(m) && m.declaring_type.as_ref().is_some_and(|t| t.name != OBJECT)
        })
}

/// What `ambiguous-invocation` reads.
#[must_use]
pub fn ambiguous_need() -> FactNeed {
    FactNeed::of(&["classDeclaration"], &[FactKind::Type, FactKind::Members])
}

/// A call inside a nested class of a method that both an outer class and a superclass declare.
pub fn ambiguous_invocation() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == "classDeclaration") {
            let Some(members) = types.members_of(&visit.node.span) else {
                continue;
            };
            let outer = reachable_outers(&visit, members, types);
            if !outer.is_empty() {
                found.extend(ambiguous_calls(visit.node, &outer, members));
            }
        }
        found
    })
}

/// A class around a nested class, and whether the nested class has an instance of it to call on.
struct Outer<'a> {
    class: &'a SyntaxNode,
    has_instance: bool,
}

/// The outer classes whose methods a nested class can mean by a bare name. A class that the nested
/// class extends is none: its method and the inherited one are one declaration.
fn reachable_outers<'a>(nested: &Visit<'a>, members: &TypeMembers, types: &UnitTypeFacts) -> Vec<Outer<'a>> {
    let chain = nested.chain();
    chain
        .iter()
        .enumerate()
        .take(nested.ancestors.len())
        .filter(|(_, node)| node.kind == "classDeclaration")
        .filter(|(_, class)| {
            types.type_of(&class.span).is_none_or(|outer| {
                members.ancestors.iter().all(|above| above.name != outer.name)
            })
        })
        .map(|(at, class)| Outer { class, has_instance: !chain[at + 1..].iter().any(|node| is_static(node)) })
        .collect()
}

/// Whether the code below `node` has no instance of the class around it: a static member, or a type
/// that is static by its kind.
fn is_static(node: &SyntaxNode) -> bool {
    const STATIC_KINDS: [&str; 4] =
        ["interfaceDeclaration", "enumDeclaration", "recordDeclaration", "annotationTypeDeclaration"];
    STATIC_KINDS.contains(&node.kind.as_str())
        || node.kind == "classBodyDeclaration"
        && (node.child("'static'").is_some() || holder_modifiers(node).iter().any(|m| m == "static"))
}

fn ambiguous_calls(
    inner: &SyntaxNode,
    outer: &[Outer<'_>],
    members: &TypeMembers,
) -> Vec<ward_analysis_api::domain::ir::Span> {
    let own: BTreeSet<String> = methods_of(inner).into_iter().map(name).collect();
    all_descendants(inner)
        .into_iter()
        .filter(|call| call.kind == EXPRESSION)
        .filter_map(|call| match call.children.as_slice() {
            [only] if only.kind == "methodCall" => Some((call, only)),
            _ => None,
        })
        .filter(|(_, invoked)| {
            let method = name(invoked);
            let count = argument_count(invoked);
            !own.contains(&method)
                && inherits(members, &method, count)
                && outer.iter().any(|ty| offers(ty, &method, count))
        })
        .map(|(call, _)| call.span)
        .collect()
}

fn argument_count(invoked: &SyntaxNode) -> usize {
    all_descendants(invoked)
        .into_iter()
        .find(|n| n.kind == "expressionList")
        .map_or(0, |list| kids(list, EXPRESSION).len())
}

fn inherits(members: &TypeMembers, method: &str, count: usize) -> bool {
    members.inherited_methods.iter().any(|m| {
        m.name == method
            && m.parameters.len() == count
            && m.declaring_type.as_ref().is_some_and(|t| t.name != OBJECT)
    })
}

/// Whether the outer class declares the method and the nested class can call it.
fn offers(outer: &Outer<'_>, method: &str, count: usize) -> bool {
    members_of(outer.class)
        .iter()
        .filter(|member| outer.has_instance || is_static(member.holder))
        .map(|member| member.node)
        .any(|m| m.kind == "methodDeclaration" && name(m) == method && parameter_types(m).len() == count)
}
