//! Checks of expressions whose meaning depends on the type of an operand: a bit mask that is always
//! zero, a `remove` that reads as a value but removes an index, a boxing written out, an `if` chain
//! over an enum, a method reference that restates a functional interface and a `toString` call that
//! reaches the default implementation. Facts that are missing mean no finding.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::finder_checks::TypedFind;
use crate::domain::checks::type_compat::{expressions, only_argument, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ConstantValue, FactKind, TypeKind, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const OBJECT: &str = "java.lang.Object";
const LIST: &str = "java.util.List";
const INTEGER: &str = "java.lang.Integer";
const BITWISE_AND: &str = "'&'";
const EQUALS_OPERATOR: &str = "'=='";
const METHOD_REFERENCE: &str = "'::'";
const IF: &str = "'if'";
const ELSE: &str = "'else'";
const OPEN: &str = "'('";
const CLOSE: &str = "')'";
const IF_CONDITION: usize = 2;
const IF_ELSE_KEYWORD: usize = 5;
const IF_ELSE: usize = 6;
const BOXES: [(&str, &str); 8] = [
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("short", "java.lang.Short"),
    ("byte", "java.lang.Byte"),
    ("double", "java.lang.Double"),
    ("float", "java.lang.Float"),
    ("boolean", "java.lang.Boolean"),
    ("char", "java.lang.Character"),
];

/// What `erroneous-bitwise-expression` reads.
#[must_use]
pub fn constant_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Constant])
}

/// A `&` of two non-zero constants whose bits do not meet.
pub fn zero_mask() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|node| match node.children.as_slice() {
                [left, op, right] if op.kind == BITWISE_AND => {
                    matches!(
                        (types.constant(&left.span), types.constant(&right.span)),
                        (Some(ConstantValue::Long(a)), Some(ConstantValue::Long(b))) if *a != 0 && *b != 0 && a & b == 0
                    )
                }
                _ => false,
            })
            .map(|node| node.span)
            .collect()
    })
}

/// What the call and operand checks read.
#[must_use]
pub fn call_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

fn is_primitive(ty: &TypeRef, name: &str) -> bool {
    ty.primitive && ty.array_depth == 0 && ty.name == name
}

/// A `remove(int)` of a `List<Integer>` whose argument is an `int` not written as a conversion.
pub fn list_remove_ambiguous() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| removes_by_index_of_integers(call, types))
            .map(|call| call.span)
            .collect()
    })
}

/// Whether a block comment before the argument, `/* index */`, says that the position is meant.
fn labelled_index(call: &SyntaxNode) -> bool {
    let arguments = call
        .children
        .iter()
        .find(|part| part.kind == "methodCall")
        .and_then(|method| method.children.iter().find(|part| part.kind == "arguments"));
    arguments.is_some_and(|arguments| {
        arguments.children.iter().take_while(|part| part.kind != "expressionList").any(|part| {
            let written = part.fields.get("text").map_or("", String::as_str);
            let inner = written.strip_prefix("/*").and_then(|rest| rest.strip_suffix("*/"));
            part.kind == "comment" && inner.is_some_and(|label| label.trim().trim_end_matches('=').trim_end() == "index")
        })
    })
}

fn removes_by_index_of_integers(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(target), Some(receiver), Some(argument)) =
        (types.call_target(&call.span), receiver_of(call), only_argument(call))
    else {
        return false;
    };
    let written = text(argument);
    let explicit = written.starts_with('(') || written.ends_with(".intValue()");
    let list_of_integers = types.type_of(&receiver.span).is_some_and(|held| {
        held.arguments.len() == 1
            && held.arguments[0].name == INTEGER
            && (held.name == LIST
                || types
                .members_of(&receiver.span)
                .is_some_and(|m| m.ancestors.iter().any(|a| a.name == LIST)))
    });
    target.name == "remove"
        && matches!(target.parameters.as_slice(), [only] if is_primitive(only, "int"))
        && list_of_integers
        && !explicit
        && !labelled_index(call)
        && types.type_of(&argument.span).is_some_and(|ty| is_primitive(ty, "int"))
}

/// What `unnecessary-boxed-assignment` reads.
#[must_use]
pub fn boxing_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION, "typeType"], &[FactKind::Call, FactKind::Type])
}

/// A variable declared with a box type and initialised with `Box.valueOf(primitive)`.
pub fn explicit_boxing() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "variableDeclarator")
            .iter()
            .filter_map(|visit| {
                let declared = visit.ancestors.iter().rev().find_map(|a| {
                    a.children.iter().find(|c| c.kind == "typeType")
                })?;
                let initializer = visit
                    .node
                    .children
                    .iter()
                    .find(|c| c.kind == "variableInitializer")?
                    .children
                    .first()
                    .filter(|c| c.kind == EXPRESSION)?;
                boxes_explicitly(initializer, declared, types).then_some(initializer.span)
            })
            .collect()
    })
}

fn boxes_explicitly(call: &SyntaxNode, declared: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(target), Some(argument), Some(have)) = (
        types.call_target(&call.span),
        only_argument(call),
        types.type_of(&declared.span),
    ) else {
        return false;
    };
    let Some(owner) = target.declaring_type.as_ref().map(|t| t.name.as_str()) else {
        return false;
    };
    let primitive = BOXES.iter().find(|(_, boxed)| *boxed == owner).map(|(p, _)| *p);
    target.is_static
        && target.name == "valueOf"
        && have.array_depth == 0
        && have.name == owner
        && matches!((target.parameters.as_slice(), primitive), ([only], Some(p)) if is_primitive(only, p))
        && primitive.is_some_and(|p| types.type_of(&argument.span).is_some_and(|ty| is_primitive(ty, p)))
}

/// What the enum chain check reads.
#[must_use]
pub fn enum_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION, STATEMENT],
        &[FactKind::Call, FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

fn unparenthesized(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [open, inner, close] if open.kind == OPEN && close.kind == CLOSE => unparenthesized(inner),
        _ => node,
    }
}

/// The compared expression of `x == E.C`, `E.C == x`, `x.equals(E.C)` or `E.C.equals(x)` when `E`
/// is an enum and `C` one of its constants.
fn enum_operand<'a>(condition: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<&'a SyntaxNode> {
    let node = unparenthesized(condition);
    let (left, right) = match node.children.as_slice() {
        [left, op, right] if op.kind == EQUALS_OPERATOR => (left, right),
        _ => (receiver_of(node)?, only_argument(node).filter(|_| invoked_name(node) == "equals")?),
    };
    [(left, right), (right, left)]
        .into_iter()
        .find(|(operand, constant)| names_constant_of_operand_type(operand, constant, types))
        .map(|(operand, _)| operand)
}

fn names_constant_of_operand_type(operand: &SyntaxNode, constant: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let is_enum = types.shape_of(&operand.span).is_some_and(|s| s.kind == TypeKind::Enum);
    let same = types.type_of(&operand.span).zip(types.type_of(&constant.span)).is_some_and(|(a, b)| a == b);
    let written = text(constant);
    let last = written.rsplit('.').next().unwrap_or_default();
    let field = types
        .members_of(&constant.span)
        .is_some_and(|m| m.fields.iter().any(|f| f.name == last && f.is_static));
    let is_constant = !written.contains('(') && field && text(operand) != written;
    is_enum && same && is_constant
}

fn if_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, Option<&SyntaxNode>)> {
    if node.kind != STATEMENT || node.children.first()?.kind != IF {
        return None;
    }
    let condition = node.children.get(IF_CONDITION)?;
    let other = node.children.get(IF_ELSE_KEYWORD).filter(|keyword| keyword.kind == ELSE).and_then(|_| node.children.get(IF_ELSE));
    Some((condition, other))
}

/// An `if` that compares an enum with a constant and has an `else if` that compares the same
/// operand with another: the head of the chain.
pub fn enum_if_chain() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == STATEMENT)
            .iter()
            .filter(|visit| !is_else_branch(visit.node, visit.parent()))
            .filter(|visit| {
                let Some((condition, Some(other))) = if_parts(visit.node) else { return false };
                let (Some(first), Some((next, _))) = (enum_operand(condition, types), if_parts(other)) else {
                    return false;
                };
                enum_operand(next, types).is_some_and(|second| text(second) == text(first))
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn is_else_branch(node: &SyntaxNode, parent: Option<&SyntaxNode>) -> bool {
    parent.is_some_and(|p| {
        p.children.iter().next_back().is_some_and(|last| last.span == node.span)
            && p.children.iter().rev().nth(1).is_some_and(|c| c.kind == ELSE)
    })
}

/// A method reference `variable::method` passed where the variable itself fits: the method is the
/// one abstract method of the variable's type, which is the type the parameter declares.
pub fn redundant_method_reference() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| restates_interface(visit.node, &visit.ancestors, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn restates_interface(node: &SyntaxNode, above: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let [qualifier, op, method] = node.children.as_slice() else { return false };
    let [.., call, _, _, _] = above else { return false };
    let written = text(qualifier);
    let plain = written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    if op.kind != METHOD_REFERENCE || call.kind != EXPRESSION || !plain {
        return false;
    }
    let (Some(target), Some(have), Some(members)) = (
        types.call_target(&call.span).filter(|t| !t.is_varargs),
        types.type_of(&qualifier.span).filter(|t| t.array_depth == 0 && !t.primitive),
        types.members_of(&qualifier.span),
    ) else {
        return false;
    };
    let position = call_arguments(call).iter().position(|argument| argument.span == node.span);
    let declared = position.and_then(|at| target.parameters.get(at));
    declared.is_some_and(|parameter| parameter.name == have.name && parameter.array_depth == 0)
        && single_abstract_method(members).is_some_and(|only| only == text(method))
}

fn single_abstract_method(members: &TypeMembers) -> Option<String> {
    let mut found: Vec<&str> = members
        .methods
        .iter()
        .chain(members.inherited_methods.iter())
        .filter(|m| m.is_abstract == Some(true))
        .filter(|m| !matches!(m.name.as_str(), "equals" | "hashCode" | "toString"))
        .map(|m| m.name.as_str())
        .collect();
    found.sort_unstable();
    found.dedup();
    match found.as_slice() {
        [only] => Some((*only).to_owned()),
        _ => None,
    }
}

/// A `toString()` call on a final class that declares none and inherits only the one of `Object`.
pub fn default_to_string() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| invoked_name(call) == "toString" && call_arguments(call).is_empty())
            .filter(|call| receiver_of(call).is_some_and(|receiver| inherits_default(receiver, types)))
            .map(|call| call.span)
            .collect()
    })
}

fn inherits_default(receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(ty), Some(shape), Some(members)) = (
        types.type_of(&receiver.span),
        types.shape_of(&receiver.span),
        types.members_of(&receiver.span),
    ) else {
        return false;
    };
    let generated = members.annotations.iter().any(|a| a.starts_with("lombok."));
    let complete = members.unresolved_methods == 0
        && shape.supertypes.iter().all(|s| members.ancestors.iter().any(|a| a.name == s.name));
    let declared = members
        .methods
        .iter()
        .chain(members.inherited_methods.iter())
        .any(|m| m.name == "toString" && m.declaring_type.as_ref().is_none_or(|d| d.name != OBJECT));
    ty.array_depth == 0 && !ty.primitive && shape.kind == TypeKind::Class && shape.is_final && complete && !generated && !declared
}

const HASH_BASED: [&str; 8] = [
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.concurrent.ConcurrentHashMap",
    "java.util.WeakHashMap",
    "java.util.Hashtable",
    "com.google.common.collect.HashMultimap",
];

/// What `discouraged-hash-key` reads.
#[must_use]
pub fn hash_key_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type, FactKind::Members])
}

/// A hash-based set or map that is created for elements or keys of a type the project lists, or a
/// subtype of one. With no listed type nothing is reported.
pub fn unsuitable_hash_key(unsuitable: std::collections::BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        if unsuitable.is_empty() {
            return Vec::new();
        }
        expressions(root)
            .into_iter()
            .filter(|node| creates_hash_container(node, types))
            .filter(|node| key_is_unsuitable(node, types, &unsuitable))
            .map(|node| node.span)
            .collect()
    })
}

fn creates_hash_container(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let creation = node.children.first().is_some_and(|c| c.kind == "'new'");
    let factory = types.call_target(&node.span).is_some_and(|t| t.is_static && t.name.starts_with("new"));
    (creation || factory) && types.type_of(&node.span).is_some_and(|t| HASH_BASED.contains(&t.name.as_str()))
}

fn key_is_unsuitable(node: &SyntaxNode, types: &UnitTypeFacts, unsuitable: &std::collections::BTreeSet<String>) -> bool {
    let Some(key) = types.type_of(&node.span).and_then(|t| t.arguments.first()) else { return false };
    let supertypes = types
        .members_of(&node.span)
        .and_then(|m| m.components.first())
        .and_then(|c| c.members.as_ref())
        .map(|m| &m.ancestors);
    key.array_depth == 0
        && (unsuitable.contains(&key.name)
            || supertypes.is_some_and(|above| above.iter().any(|a| unsuitable.contains(&a.name))))
}
