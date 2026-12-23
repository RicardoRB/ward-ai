//! Operands that identity is the right question for: `this`, a sentinel, what a call gave back
//! for the other operand, and the proxy of an `InvocationHandler`.
use super::dominance::{member_start, written_targets};
use super::identity_shortcut::{strip, uncast};
use super::jnodes::{flat, kid, kids, name};
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FieldRef, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const STRING: &str = "java.lang.String";
const HANDLER: &str = "java.lang.reflect.InvocationHandler";
const INVOKE: &str = "invoke";
/// The boxes whose equal values may be different objects; `Boolean` has two constants only.
const BOXES: [&str; 7] = [
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];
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

/// Whether the operand is a `static final` field whose value has an identity of its own. A string
/// or a box has one only when the field creates it with `new`.
pub(super) fn is_sentinel(root: &SyntaxNode, visit: &Visit, operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(field) = static_final(operand, types) else {
        return false;
    };
    let shared = |ty: &TypeRef| ty.name == STRING || BOXES.contains(&ty.name.as_str());
    field.ty.as_ref().is_some_and(|ty| !shared(ty)) || created(root, visit, operand, &field.name)
}

/// Whether the declaration of the field `wanted` in this file creates it with `new`.
fn created(root: &SyntaxNode, visit: &Visit, operand: &SyntaxNode, wanted: &str) -> bool {
    let declaring = match operand.children.as_slice() {
        [qualifier, _, _] => {
            let written = flat(qualifier);
            let simple = written.rsplit('.').next().unwrap_or_default().to_owned();
            all_descendants(root)
                .into_iter()
                .filter(|node| TYPE_DECLARATIONS.contains(&node.kind.as_str()) && name(node) == simple)
                .collect()
        }
        _ => visit
            .ancestors
            .iter()
            .rev()
            .copied()
            .filter(|node| TYPE_DECLARATIONS.contains(&node.kind.as_str()))
            .collect::<Vec<_>>(),
    };
    declaring
        .into_iter()
        .find_map(|ty| initializer(ty, wanted))
        .is_some_and(|value| value.children.first().is_some_and(|first| text(first) == "new"))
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
            kid(node, "variableDeclaratorId").map_or_else(|| name(node), name) == wanted
        })
        .and_then(|node| kid(node, "variableInitializer"))
        .and_then(|value| kid(value, EXPRESSION))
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
        "variableDeclarator" => kid(node, "variableDeclaratorId")
            .filter(|id| named(id))
            .and_then(|_| kid(node, "variableInitializer"))
            .and_then(|value| kid(value, EXPRESSION)),
        "localVariableDeclaration" => kid(node, EXPRESSION).filter(|_| named(node)),
        "enhancedForControl" => kid(node, "variableDeclaratorId")
            .filter(|id| named(id))
            .and_then(|_| kid(node, EXPRESSION)),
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
    let Some(made) = kid(value, "methodCall") else {
        return false;
    };
    let receiver = value.children.first().filter(|first| first.kind == EXPRESSION);
    let arguments = kid(made, "arguments")
        .and_then(|list| kid(list, "expressionList"))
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
    let overrides = types.at(&method.span).overrides.iter().any(|target| {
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
    kid(method, "formalParameters")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|node| node.kind == "variableDeclaratorId")
        .map(name)
        .collect()
}

fn lambda_parameters(lambda: &SyntaxNode) -> Vec<String> {
    let Some(parameters) = kid(lambda, "lambdaParameters") else {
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
            || is_proxy(visit, operand, types)
    }) || returned_argument(visit, left, right)
}
