//! Operands that identity is the right question for: `this`, a sentinel, a fresh object that
//! equals no other, what a call gave back for the other operand, and the proxy of an
//! `InvocationHandler`.
use crate::domain::checks::dominance::{member_start, written_targets};
use crate::domain::checks::equality::identity_shortcut::{strip, uncast};
use crate::domain::checks::equality::identity_types::{equals_is_identity, equals_is_unknown};
use crate::domain::checks::jnodes::{flat, kids, name};
use crate::domain::checks::finder_checks::all_descendants;
use crate::domain::checks::equality::value_class::is_value;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FieldRef, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const STRING: &str = "java.lang.String";
const HANDLER: &str = "java.lang.reflect.InvocationHandler";
const INVOKE: &str = "invoke";
/// Its two constants are the only boxes of it in practice, unlike those of the other value types.
const BOOLEAN: &str = "java.lang.Boolean";
const NUMBER: &str = "java.lang.Number";
const OBJECT: &str = "java.lang.Object";
const TYPE_DECLARATIONS: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];

/// Whether the operand is `this` or `Outer.this`.
pub(super) fn is_this(operand: &SyntaxNode) -> bool {
    match operand.children.as_slice() {
        [primary] if primary.kind == "primary" => {
            primary.children.len() == 1 && text(&primary.children[0]) == "this"
        }
        [_, dot, this] => text(dot) == "." && text(this) == "this",
        _ => false,
    }
}

/// The `static final` field the operand reads.
fn static_final<'a>(operand: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a FieldRef> {
    types
        .field_of(&operand.span)
        .filter(|field| field.is_static && field.is_final)
}

/// Whether the operand is a compile-time constant or a `static final` field.
pub(super) fn constant_or_fixed(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.constant(&operand.span).is_some() || static_final(operand, types).is_some()
}

/// Whether the operand is a `static final` field whose value has an identity of its own. A string,
/// a number or a value-based object has one only when the field creates it with `new`.
pub(super) fn is_sentinel(root: &SyntaxNode, visit: &Visit, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(field) = static_final(operand, types) else {
        return false;
    };
    let distinct = field.ty.as_ref().is_some_and(|ty| !compares_by_value(operand, ty, types));
    distinct || created(root, visit, operand, &field.name)
}

/// Whether equal values of the operand's type may be different objects.
fn compares_by_value(operand: &SyntaxNode, ty: &TypeRef, types: &UnitTypeFacts) -> bool {
    ty.name == STRING || (is_value(ty) && ty.name != BOOLEAN) || is_number(operand, ty, types)
}

fn is_number(operand: &SyntaxNode, ty: &TypeRef, types: &UnitTypeFacts) -> bool {
    let below = || {
        types
            .members_of(&operand.span)
            .is_some_and(|members| members.ancestors.iter().any(|above| above.name == NUMBER))
    };
    ty.array_depth == 0 && !ty.primitive && (ty.name == NUMBER || below())
}

/// Whether the declaration of the field `wanted` in this file creates it with `new`.
fn created(root: &SyntaxNode, visit: &Visit, operand: &SyntaxNode, wanted: &str) -> bool {
    let qualifier = match operand.children.as_slice() {
        [qualifier, _, _] => Some(flat(qualifier)),
        _ => None,
    };
    field_value(root, visit, qualifier.as_deref(), wanted).is_some_and(is_new)
}

/// The initializer of the field `wanted`, declared by the type that `qualifier` names in this
/// file, or else by a type around the comparison.
fn field_value<'a>(root: &'a SyntaxNode, visit: &Visit<'a>, qualifier: Option<&str>, wanted: &str) -> Option<&'a SyntaxNode> {
    let is_type = |node: &&SyntaxNode| TYPE_DECLARATIONS.contains(&node.kind.as_str());
    let declaring = match qualifier {
        Some(written) => {
            let simple = written.rsplit('.').next().unwrap_or_default();
            all_descendants(root)
                .into_iter()
                .filter(|node| is_type(node) && name(node) == simple)
                .collect()
        }
        None => visit.ancestors.iter().rev().copied().filter(is_type).collect::<Vec<_>>(),
    };
    declaring.into_iter().find_map(|ty| initializer(ty, wanted))
}

fn is_new(value: &SyntaxNode) -> bool {
    value.children.first().is_some_and(|first| text(first) == "new")
}

/// Whether the operand holds an object made here that equals no other: a local or a `final` field
/// whose only value is `new` of a class that compares by identity.
fn is_fresh(root: &SyntaxNode, visit: &Visit, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let value = match types.field_of(&operand.span) {
        Some(field) if field.is_final && !field.is_static => final_field_value(root, visit, operand, &field.name, types),
        Some(_) => None,
        None => local_value(visit, operand),
    };
    value.is_some_and(|value| makes_identity(value, types))
}

/// The initializer of the `final` field the operand reads.
fn final_field_value<'a>(
    root: &'a SyntaxNode,
    visit: &Visit<'a>,
    operand: &SyntaxNode,
    wanted: &str,
    types: &UnitTypeFacts,
) -> Option<&'a SyntaxNode> {
    let qualifier = match operand.children.as_slice() {
        [qualifier, _, _] if !is_this(qualifier) => Some(types.type_of(&qualifier.span)?.name.clone()),
        _ => None,
    };
    field_value(root, visit, qualifier.as_deref(), wanted)
}

/// The initializer of the local the operand names, when its member never writes it again.
fn local_value<'a>(visit: &Visit<'a>, operand: &SyntaxNode) -> Option<&'a SyntaxNode> {
    let [primary] = operand.children.as_slice() else {
        return None;
    };
    let [identifier] = primary.children.as_slice() else {
        return None;
    };
    if primary.kind != "primary" || identifier.kind != "identifier" {
        return None;
    }
    let wanted = text(identifier);
    let path = &visit.ancestors[member_start(&visit.ancestors)?..];
    let rewritten = written_targets(path.first()?)
        .into_iter()
        .any(|(target, _)| flat(target) == wanted);
    if rewritten {
        return None;
    }
    declared_before(path, visit.node, &wanted)
}

/// The initializer of the declaration of `wanted` in a block on `path`, ahead of where the path
/// goes on. No other local or parameter may have that name there.
fn declared_before<'a>(path: &[&'a SyntaxNode], node: &SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    let children = path.iter().skip(1).copied().chain([node]);
    path.iter()
        .zip(children)
        .filter(|(parent, _)| parent.kind == "block")
        .flat_map(|(parent, child)| {
            parent
                .children
                .iter()
                .take_while(move |statement| statement.span != child.span)
        })
        .filter_map(|statement| statement.child("localVariableDeclaration"))
        .find_map(|declaration| local_initializer(declaration, wanted))
}

/// The value a local variable declaration gives `wanted`, written with its type or with `var`.
fn local_initializer<'a>(declaration: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    match declaration.child("variableDeclarators") {
        Some(list) => kids(list, "variableDeclarator")
            .into_iter()
            .find_map(|declarator| given_value(declarator, wanted)),
        None => given_value(declaration, wanted),
    }
}

/// Whether `value` creates a plain object, or one of a class whose `equals` compares identity.
fn makes_identity(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let anonymous = value.child("creator")
        .and_then(|creator| creator.child("classCreatorRest"))
        .is_some_and(|rest| rest.child("classBody").is_some());
    let Some(ty) = types.type_of(&value.span) else {
        return false;
    };
    is_new(value)
        && !anonymous
        && ty.array_depth == 0
        && (ty.name == OBJECT || (!equals_is_unknown(value, types) && equals_is_identity(value, types)))
}

/// The initializer of the field `wanted` that the type declares itself.
fn initializer<'a>(declaration: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    let mut pending = vec![declaration];
    while let Some(node) = pending.pop() {
        for child in &node.children {
            if matches!(child.kind.as_str(), "fieldDeclaration" | "constDeclaration") {
                if let Some(found) = declarator_value(child, wanted) {
                    return Some(found);
                }
            } else if !TYPE_DECLARATIONS.contains(&child.kind.as_str()) && child.kind != "block" {
                pending.push(child);
            }
        }
    }
    None
}

fn declarator_value<'a>(field: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    all_descendants(field)
        .into_iter()
        .filter(|node| matches!(node.kind.as_str(), "variableDeclarator" | "constantDeclarator"))
        .find(|node| {
            node.child("variableDeclaratorId").map_or_else(|| name(node), name) == wanted
        })
        .and_then(|node| node.child("variableInitializer"))
        .and_then(|value| value.child(EXPRESSION))
}

/// Whether one operand is what a call returned for the other one: `r = rewrite(x); r == x`.
pub(super) fn returned_argument(visit: &Visit, left: &SyntaxNode, right: &SyntaxNode) -> bool {
    let Some(start) = member_start(&visit.ancestors) else {
        return false;
    };
    let member = visit.ancestors[start];
    gave_back(member, visit.node, left, right) || gave_back(member, visit.node, right, left)
}

fn gave_back(member: &SyntaxNode, comparison: &SyntaxNode, result: &SyntaxNode, given: &SyntaxNode) -> bool {
    let given = flat(given);
    // `(r = rewrite(x)) != x`
    if let [_, operator, value] = result.children.as_slice()
        && text(operator) == "="
    {
        return calls_with(value, &given);
    }
    let local = flat(result);
    let before = comparison.span.start_offset();
    let Some((offset, value)) = reaching_value(member, &local, before) else {
        return false;
    };
    let rewritten = written_targets(member)
        .into_iter()
        .any(|(target, at)| at > offset && at < before && flat(target) == given);
    !rewritten && calls_with(value, &given)
}

/// The last value that the local `wanted` was given before `before`, and where.
fn reaching_value<'a>(member: &'a SyntaxNode, wanted: &str, before: usize) -> Option<(usize, &'a SyntaxNode)> {
    all_descendants(member)
        .into_iter()
        .filter(|node| node.span.start_offset() < before)
        .filter_map(|node| Some((node.span.start_offset(), given_value(node, wanted)?)))
        .max_by_key(|(offset, _)| *offset)
}

/// The value `node` gives the variable `wanted`: a declaration, an assignment or a loop over it.
fn given_value<'a>(node: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    let named = |id: &SyntaxNode| name(id) == wanted;
    match node.kind.as_str() {
        "variableDeclarator" => node.child("variableDeclaratorId")
            .filter(|id| named(id))
            .and_then(|_| node.child("variableInitializer"))
            .and_then(|value| value.child(EXPRESSION)),
        "localVariableDeclaration" => node.child(EXPRESSION).filter(|_| named(node)),
        "enhancedForControl" => node.child("variableDeclaratorId")
            .filter(|id| named(id))
            .and_then(|_| node.child(EXPRESSION)),
        EXPRESSION => match node.children.as_slice() {
            [left, operator, value] if text(operator) == "=" && flat(left) == wanted => Some(value),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `value`, or a branch of it, is a call that takes `given` as receiver or argument.
fn calls_with(value: &SyntaxNode, given: &str) -> bool {
    let value = uncast(value);
    if let [_, question, yes, _, no] = value.children.as_slice()
        && text(question) == "?"
    {
        return calls_with(yes, given) || calls_with(no, given);
    }
    let Some(made) = value.child("methodCall") else {
        return false;
    };
    let receiver = value.children.first().filter(|first| first.kind == EXPRESSION);
    let arguments = made.child("arguments")
        .and_then(|list| list.child("expressionList"))
        .map(|list| kids(list, EXPRESSION))
        .unwrap_or_default();
    receiver
        .into_iter()
        .chain(arguments)
        .any(|part| flat(uncast(part)) == given)
}

/// Whether the operand is the proxy that an `InvocationHandler` is given: the first parameter of
/// its lambda or of its `invoke`.
pub(super) fn is_proxy(visit: &Visit, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let wanted = flat(operand);
    let is_wanted = |parameter: Option<String>| parameter.is_some_and(|p| p == wanted);
    for (depth, node) in visit.ancestors.iter().enumerate().rev() {
        match node.kind.as_str() {
            "lambdaExpression" => {
                let parameters = lambda_parameters(node);
                if parameters.contains(&wanted) {
                    return is_wanted(parameters.into_iter().next())
                        && types.type_of(&node.span).is_some_and(|t| t.name == HANDLER);
                }
            }
            "methodDeclaration" => {
                let parameters = formal_names(node);
                if parameters.contains(&wanted) {
                    return is_wanted(parameters.into_iter().next())
                        && handles(node, &visit.ancestors[..depth], types);
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether the method is `InvocationHandler.invoke`, in a declared class or in an anonymous one.
fn handles(method: &SyntaxNode, above: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    if name(method) != INVOKE {
        return false;
    }
    let overrides = types.at(&method.span).more.overrides.iter().any(|target| {
        target.declaring_type.as_ref().is_some_and(|t| t.name == HANDLER)
    });
    overrides
        || above
            .iter()
            .rev()
            .find(|node| matches!(node.kind.as_str(), "creator" | "classDeclaration"))
            .filter(|node| node.kind == "creator")
            .is_some_and(|creator| {
                above
                    .iter()
                    .rev()
                    .skip_while(|node| node.span != creator.span)
                    .find(|node| node.kind == EXPRESSION)
                    .and_then(|made| types.type_of(&made.span))
                    .is_some_and(|t| t.name == HANDLER)
            })
}

fn formal_names(method: &SyntaxNode) -> Vec<String> {
    method.child("formalParameters")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|node| node.kind == "variableDeclaratorId")
        .map(name)
        .collect()
}

fn lambda_parameters(lambda: &SyntaxNode) -> Vec<String> {
    let Some(parameters) = lambda.child("lambdaParameters") else {
        return Vec::new();
    };
    all_descendants(parameters)
        .into_iter()
        .filter(|node| node.kind == "identifier")
        .filter(|node| !flat(node).is_empty())
        .map(flat)
        .collect::<Vec<_>>()
}

/// Whether the comparison is one that identity is meant to answer.
pub(super) fn identity_is_meant(root: &SyntaxNode, visit: &Visit, types: &UnitTypeFacts) -> bool {
    let [left, _, right] = visit.node.children.as_slice() else {
        return false;
    };
    let (left, right) = (strip(left), strip(right));
    [left, right].into_iter().any(|operand| {
        is_this(operand)
            || is_sentinel(root, visit, operand, types)
            || is_fresh(root, visit, operand, types)
            || is_proxy(visit, operand, types)
    }) || returned_argument(visit, left, right)
}
