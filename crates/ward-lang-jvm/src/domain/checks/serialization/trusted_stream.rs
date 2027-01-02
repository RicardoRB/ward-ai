//! Deserialization of bytes the program trusts: the stream a `readObject` or `readExternal` hook is
//! handed, and a stream over bytes the same method has just serialized.
use crate::domain::checks::bindings::{plain_name, reassigned, unwrapped, value_of};
use crate::domain::checks::collections::buffer_bounds::TYPE_DECLARATIONS;
use crate::domain::checks::call_readers::arguments_of;
use crate::domain::checks::jnodes::{holder_modifiers, kid, name};
use crate::domain::checks::serialization::serialized_bytes::serialized_here;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};

const OBJECT_INPUT: &str = "java.io.ObjectInputStream";
const EXTERNAL_INPUT: &str = "java.io.ObjectInput";
const EXTERNALIZABLE: &str = "java.io.Externalizable";
const BYTE_INPUT: &str = "java.io.ByteArrayInputStream";

/// Whether the `readObject` at `visit` reads a stream the program trusts.
pub(crate) fn trusted_stream(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(receiver) = visit.node.children.first().filter(|c| c.kind == "expression") else {
        return false;
    };
    is_hook_parameter(visit, receiver, types) || reads_own_bytes(visit, receiver, types)
}

/// Whether the receiver is the parameter of the enclosing
/// `private void readObject(ObjectInputStream)`, or `public void readExternal(ObjectInput)` of an
/// `Externalizable`.
fn is_hook_parameter(visit: &Visit, receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let up = &visit.ancestors;
    let Some(at) = up.iter().rposition(|n| n.kind == "methodDeclaration") else {
        return false;
    };
    let method = up[at];
    let Some(parameter) = sole_parameter(method) else {
        return false;
    };
    let stream = match name(method).as_str() {
        "readObject" if is_instance(&up[..at], "private") => OBJECT_INPUT,
        "readExternal" if is_instance(&up[..at], "public") && in_externalizable(&up[..at], types) => EXTERNAL_INPUT,
        _ => return false,
    };
    kid(method, "typeTypeOrVoid").is_some_and(|ty| text(ty) == "void")
        && plain_name(receiver).as_deref() == Some(parameter.as_str())
        && !reassigned(method, &parameter)
        && types
            .type_of(&receiver.span)
            .is_some_and(|ty| ty.name == stream && ty.array_depth == 0)
}

fn sole_parameter(method: &SyntaxNode) -> Option<String> {
    let list = kid(method, "formalParameters")?;
    let parameters: Vec<&SyntaxNode> = all_descendants(list)
        .into_iter()
        .filter(|n| n.kind == "formalParameter")
        .collect();
    let [only] = parameters.as_slice() else {
        return None;
    };
    Some(text(kid(only, "variableDeclaratorId")?))
}

/// Whether the innermost type around the method implements `Externalizable`.
fn in_externalizable(above: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    above
        .iter()
        .rfind(|n| n.kind == "creator" || TYPE_DECLARATIONS.contains(&n.kind.as_str()))
        .and_then(|declaration| types.members_of(&declaration.span))
        .is_some_and(|members| members.ancestors.iter().any(|a| a.name == EXTERNALIZABLE))
}

fn is_instance(above: &[&SyntaxNode], access: &str) -> bool {
    above
        .iter()
        .rfind(|n| n.kind == "classBodyDeclaration")
        .map(|member| holder_modifiers(member))
        .is_some_and(|written| {
            written.iter().any(|m| m == access) && !written.iter().any(|m| m == "static")
        })
}

/// Whether the receiver is `new ObjectInputStream(new ByteArrayInputStream(bytes))` of bytes the
/// method serialized itself, either step possibly held in a local.
fn reads_own_bytes<'a>(visit: &Visit<'a>, receiver: &'a SyntaxNode, types: &UnitTypeFacts) -> bool {
    let stream = unwrapped(value_of(visit, receiver));
    if !is_object_input(stream, types) {
        return false;
    }
    let Some(source) = arguments_of(stream).first().copied() else {
        return false;
    };
    let source = unwrapped(value_of(visit, source));
    let over_bytes = types
        .type_of(&source.span)
        .is_some_and(|ty| ty.name == BYTE_INPUT);
    over_bytes
        && arguments_of(source)
            .first()
            .is_some_and(|bytes| serialized_here(visit, bytes, types))
}

fn is_object_input(creation: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    kid(creation, "creator").is_some()
        && (types
            .type_of(&creation.span)
            .is_some_and(|ty| ty.name == OBJECT_INPUT)
            || types
            .members_of(&creation.span)
            .is_some_and(|m| m.ancestors.iter().any(|a| a.name == OBJECT_INPUT)))
}
