//! Whether the uses of a map hold one lock that is one object for every thread that reaches the map.
use crate::domain::checks::bindings::{Binding, plain_name, resolve};
use crate::domain::checks::jnodes::{holder_modifiers, kid, name};
use crate::domain::checks::style_nodes::TYPE_KINDS;
use super::held;
use super::names::{BODIES, MEMBER, body_of, declared_field, declaring_body, type_named};
use super::places::is_deferred;
use super::{Access, Subject};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

pub(super) fn share_a_lock(accesses: &[&Access<'_>], subject: &Subject<'_>) -> bool {
    let mut held = accesses.iter().map(|access| locks(access, subject));
    let Some(first) = held.next() else { return true };
    let common = held.fold(first, |common, next| common.intersection(&next).cloned().collect());
    !common.is_empty()
}

/// The locks held at the place of `access`, up to the method it stands in or the function that is
/// kept for later: neither holds the locks of the code around it.
fn locks(access: &Access<'_>, subject: &Subject<'_>) -> BTreeSet<String> {
    let visit = &access.visit;
    let mut held = BTreeSet::new();
    for (at, node) in visit.ancestors.iter().enumerate().rev() {
        if is_deferred(node, &visit.ancestors[..at]) {
            break;
        }
        if node.kind == "block" {
            held.extend(held::in_block(access, at, subject));
        }
        if node.kind == "statement" && node.children.first().is_some_and(|c| c.kind == "'synchronized'") {
            let lock = kid(node, "expression").map(|lock| Visit { node: lock, ancestors: visit.ancestors[..=at].to_vec() });
            held.extend(lock.and_then(|lock| lock_of(&lock, subject)));
        } else if node.kind == MEMBER && kid(node, "memberDeclaration").is_some() {
            if holder_modifiers(node).iter().any(|m| m == "synchronized") {
                held.extend(method_lock(node, &visit.ancestors[..at], subject));
            }
            break;
        }
    }
    held
}

/// The identity of the object a `synchronized` statement locks, when it is shown to be one for
/// every use of the map: a class, `this` of the holder of an instance map, or a field. A local, a
/// parameter, a `new` object and the result of a call are none. It is the monitor of the object, so a
/// `Lock` field here is another lock than its `lock()`.
fn lock_of(lock: &Visit<'_>, subject: &Subject<'_>) -> Option<String> {
    let written = text(lock.node);
    if let Some(class) = written.strip_suffix(".class") {
        return Some(class_lock(&lock.ancestors, class));
    }
    if written == "this" || written.ends_with(".this") {
        return this_lock(&lock.ancestors, written.strip_suffix(".this"), subject);
    }
    let (body, field) = named_field(lock)?;
    field_lock(body, &field, subject)
}

/// The class body and name of the field that `name`, `this.name`, `Outer.this.name` or
/// `Holder.NAME` stands for. A local and a parameter are no field.
pub(super) fn named_field<'a>(at: &Visit<'a>) -> Option<(&'a SyntaxNode, String)> {
    if let Some(written) = plain_name(at.node) {
        let field = !matches!(resolve(at, &written), Some(Binding::Local { .. } | Binding::Parameter));
        return field.then(|| declaring_body(at, &written)).flatten().map(|body| (body, written));
    }
    let written = text(at.node);
    let (receiver, field) = written.rsplit_once('.')?;
    Some((selected_body(at, receiver)?, field.to_owned()))
}

/// The class body that `receiver` of `receiver.field` selects in this file.
fn selected_body<'a>(lock: &Visit<'a>, receiver: &str) -> Option<&'a SyntaxNode> {
    if receiver == "this" {
        return lock.ancestors.iter().rev().copied().find(|a| BODIES.contains(&a.kind.as_str()));
    }
    body_of(type_named(&lock.ancestors, receiver.strip_suffix(".this").unwrap_or(receiver))?)
}

/// A static field is one object. An instance field is one for the map of one object only when it
/// belongs to that object or to one around it, never for a static map.
pub(super) fn field_lock(body: &SyntaxNode, field: &str, subject: &Subject<'_>) -> Option<String> {
    let (member, declarator) = declared_field(body, field)?;
    let is_static = holder_modifiers(member).iter().any(|m| m == "static");
    (is_static || (!subject.is_static && is_around(body, subject))).then(|| format!("field@{}", declarator.span.start_offset()))
}

fn is_around(body: &SyntaxNode, subject: &Subject<'_>) -> bool {
    subject.bodies.iter().any(|around| std::ptr::eq(*around, body))
}

fn class_lock(ancestors: &[&SyntaxNode], class: &str) -> String {
    type_named(ancestors, class)
        .map_or_else(|| format!("class {class}"), |declaration| format!("class@{}", declaration.span.start_offset()))
}

/// `this` or `Class.this`, a lock of an instance map only when it is the holder or an object around
/// it: each object of a class inside the holder is another lock.
fn this_lock(ancestors: &[&SyntaxNode], class: Option<&str>, subject: &Subject<'_>) -> Option<String> {
    let mut declarations = ancestors.iter().rev().filter(|a| TYPE_KINDS.contains(&a.kind.as_str()));
    let declaration = match class {
        Some(class) => declarations.find(|d| name(d) == class),
        None => declarations.next(),
    }?;
    let holds = declaration.children.iter().any(|child| is_around(child, subject));
    (!subject.is_static && holds).then(|| format!("this@{}", declaration.span.start_offset()))
}

fn method_lock(member: &SyntaxNode, ancestors: &[&SyntaxNode], subject: &Subject<'_>) -> Option<String> {
    if !holder_modifiers(member).iter().any(|m| m == "static") {
        return this_lock(ancestors, None, subject);
    }
    let declaration = ancestors.iter().rev().find(|a| TYPE_KINDS.contains(&a.kind.as_str()))?;
    Some(format!("class@{}", declaration.span.start_offset()))
}
