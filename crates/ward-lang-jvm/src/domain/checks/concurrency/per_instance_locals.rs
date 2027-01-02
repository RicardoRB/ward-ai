//! What ties a `ThreadLocal` field to its object, so that no static field could be declared in its
//! place: a type variable of the class in its type, or a first value that reads the object.
use crate::domain::checks::bindings::{Binding, resolve};
use crate::domain::checks::jnodes::{holder_modifiers, kids, name};
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::style_nodes::TYPE_KINDS;
use crate::domain::checks::finder_checks::{all_descendants, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const MEMBER: &str = "classBodyDeclaration";
const ANONYMOUS: &str = "classCreatorRest";

/// The class that declares the field of a check, seen from the field.
struct Holder<'a> {
    body: &'a SyntaxNode,
    /// The nodes from the root down to the body, the body last.
    path: Vec<&'a SyntaxNode>,
}

/// Whether the field of `visit` holds state of its own object, which a static field could not.
pub fn holds_object_state(visit: &Visit<'_>) -> bool {
    names_type_variable(visit) || first_values(visit).iter().any(|value| reads_the_object(visit, value)) || filled_by_methods(visit)
}

/// The methods that put something into a container.
const FILLS: [&str; 10] = ["add", "addFirst", "addLast", "put", "putIfAbsent", "push", "offer", "compute", "computeIfAbsent", "merge"];

/// Whether the methods of the class put entries into the value the field holds for a thread, or set
/// it from the object: a static field would mix what the objects put there.
fn filled_by_methods(visit: &Visit<'_>) -> bool {
    let Some(holder) = holder(visit) else { return false };
    let fields: Vec<String> = descendants(visit.node, "variableDeclaratorId").into_iter().map(name).collect();
    visits(holder.body, &|k| k == "expression").into_iter().any(|mut found| {
        let [receiver, dot, call] = found.node.children.as_slice() else { return false };
        if dot.kind != "'.'" || call.kind != "methodCall" {
            return false;
        }
        let mut ancestors = holder.path[..holder.path.len() - 1].to_vec();
        ancestors.append(&mut found.ancestors);
        let at = Visit { node: found.node, ancestors };
        let called = name(call);
        (FILLS.contains(&called.as_str()) && held_value(&at, receiver, &fields) && !cleared_before(&at, receiver))
            || (called == "set" && is_field(&text(receiver), &fields) && sets_from_object(visit, &at, call))
    })
}

/// Whether the method empties the value before it fills it, so it is a scratch value that keeps
/// nothing for the object.
fn cleared_before(fill: &Visit<'_>, receiver: &SyntaxNode) -> bool {
    let Some(method) = fill.ancestors.iter().rev().find(|a| a.kind == "methodDeclaration") else { return false };
    let written = text(receiver);
    visits(method, &|k| k == "expression").into_iter().any(|found| {
        let [held, dot, call] = found.node.children.as_slice() else { return false };
        dot.kind == "'.'"
            && call.kind == "methodCall"
            && name(call) == "clear"
            && text(held) == written
            && found.node.span.start_offset() < fill.node.span.start_offset()
    })
}

fn is_field(written: &str, fields: &[String]) -> bool {
    let field = written.strip_prefix("this.").unwrap_or(written);
    fields.iter().any(|f| f == field)
}

fn gets_field(written: &str, fields: &[String]) -> bool {
    written.split_once(".get()").is_some_and(|(receiver, _)| is_field(receiver, fields))
}

/// Whether the expression is what the field holds: `field.get()`, or a local given it.
fn held_value(at: &Visit<'_>, expression: &SyntaxNode, fields: &[String]) -> bool {
    let written = text(expression);
    if gets_field(&written, fields) {
        return true;
    }
    matches!(resolve(at, &written), Some(Binding::Local { value: Some(value), .. }) if gets_field(&text(value), fields))
}

fn sets_from_object<'a>(field: &Visit<'a>, at: &Visit<'a>, call: &'a SyntaxNode) -> bool {
    visits(call, &|k| k == "expression").into_iter().any(|mut value| {
        let mut ancestors = at.ancestors.clone();
        ancestors.push(at.node);
        ancestors.append(&mut value.ancestors);
        reads_the_object(field, &Visit { node: value.node, ancestors })
    })
}

/// Whether the written type uses a type variable of an enclosing class.
fn names_type_variable(visit: &Visit<'_>) -> bool {
    let Some(ty) = visit.node.child("typeType") else { return false };
    let variables: Vec<String> = visit
        .ancestors
        .iter()
        .filter(|a| TYPE_KINDS.contains(&a.kind.as_str()))
        .filter_map(|a| a.child("typeParameters"))
        .flat_map(|list| kids(list, "typeParameter"))
        .map(name)
        .collect();
    all_descendants(ty).into_iter().filter(|n| n.kind == "typeIdentifier").any(|id| variables.contains(&text(id)))
}

/// The values the field starts from: its initializer, and what a constructor or an initializer
/// block of its class assigns to it, each with its ancestors.
fn first_values<'a>(visit: &Visit<'a>) -> Vec<Visit<'a>> {
    let Some(holder) = holder(visit) else { return Vec::new() };
    let mut values = Vec::new();
    let declarators = visit.node.child("variableDeclarators").into_iter().flat_map(|list| kids(list, "variableDeclarator"));
    for declarator in declarators {
        let Some(value) = declarator.child("variableInitializer").and_then(|v| v.child("expression")) else { continue };
        let mut ancestors = visit.ancestors.clone();
        ancestors.push(visit.node);
        values.push(Visit { node: value, ancestors });
    }
    let fields: Vec<String> = descendants(visit.node, "variableDeclaratorId").into_iter().map(name).collect();
    for member in kids(holder.body, MEMBER).into_iter().filter(|m| builds_the_object(m)) {
        values.extend(assigned(&holder, member, &fields));
    }
    values
}

fn holder<'a>(visit: &Visit<'a>) -> Option<Holder<'a>> {
    let at = visit.ancestors.iter().rposition(|a| a.kind == MEMBER)?.checked_sub(1)?;
    Some(Holder { body: visit.ancestors[at], path: visit.ancestors[..=at].to_vec() })
}

fn builds_the_object(member: &SyntaxNode) -> bool {
    let constructor = member.child("memberDeclaration").is_some_and(|m| m.child("constructorDeclaration").is_some());
    let block = member.child("block").is_some() && member.child("'static'").is_none();
    constructor || block
}

fn assigned<'a>(holder: &Holder<'a>, member: &'a SyntaxNode, fields: &[String]) -> Vec<Visit<'a>> {
    visits(member, &|k| k == "expression")
        .into_iter()
        .filter(|v| is_assignment(v.node))
        .filter_map(|v| {
            let [target, _, value] = v.node.children.as_slice() else { return None };
            let written = text(target);
            let field = written.strip_prefix("this.").unwrap_or(&written);
            fields.iter().any(|f| f == field).then(|| {
                let mut ancestors = holder.path.clone();
                ancestors.extend(&v.ancestors);
                ancestors.push(v.node);
                Visit { node: value, ancestors }
            })
        })
        .collect()
}

/// Whether the value reads `this`, an instance field, an instance method or a constructor parameter.
fn reads_the_object(field: &Visit<'_>, value: &Visit<'_>) -> bool {
    let Some(holder) = holder(field) else { return false };
    let mut parts = visits(value.node, &|k| matches!(k, "primary" | "methodCall" | "expression"));
    for part in &mut parts {
        let mut ancestors = value.ancestors.clone();
        ancestors.extend(&part.ancestors);
        part.ancestors = ancestors;
    }
    parts.iter().any(|part| match part.node.kind.as_str() {
        "primary" => reads_this(part) || reads_name(&holder, part),
        "methodCall" => calls_instance_method(&holder, part),
        _ => qualified_this(part),
    })
}

/// `this` outside the anonymous classes of the value, where it stands for the object of the field.
fn reads_this(primary: &Visit<'_>) -> bool {
    let is_this = primary.node.children.first().is_some_and(|c| c.kind == "'this'");
    is_this && !primary.ancestors.iter().any(|a| a.kind == ANONYMOUS)
}

fn qualified_this(expression: &Visit<'_>) -> bool {
    matches!(expression.node.children.as_slice(), [_, dot, this] if dot.kind == "'.'" && this.kind == "'this'")
}

/// A simple name that stands for an instance field of the class or for a constructor parameter, or
/// a local given a value that does.
fn reads_name(holder: &Holder<'_>, primary: &Visit<'_>) -> bool {
    let Some(written) = primary.node.children.first().filter(|c| c.kind == "identifier").map(text) else { return false };
    match resolve(primary, &written) {
        Some(Binding::Field) => is_instance_field(holder, primary, &written),
        Some(Binding::Parameter) => is_constructor_parameter(primary, &written),
        Some(Binding::Local { value: Some(value), .. }) => {
            let at = Visit { node: value, ancestors: primary.ancestors.clone() };
            value.span.end_offset() <= primary.node.span.start_offset() && local_reads_object(holder, &at)
        }
        _ => false,
    }
}

fn local_reads_object(holder: &Holder<'_>, value: &Visit<'_>) -> bool {
    visits(value.node, &|k| k == "primary").into_iter().any(|mut part| {
        let mut ancestors = value.ancestors.clone();
        ancestors.extend(&part.ancestors);
        part.ancestors = ancestors;
        reads_this(&part) || reads_name(holder, &part)
    })
}

/// Whether the nearest declaration of the field is a non-static one of the class or around it.
fn is_instance_field(holder: &Holder<'_>, at: &Visit<'_>, field: &str) -> bool {
    at.ancestors
        .iter()
        .rev()
        .filter(|a| a.kind == "classBody" || a.kind == "enumBodyDeclarations")
        .find_map(|body| {
            let member = kids(body, MEMBER).into_iter().find(|member| declares_field(member, field))?;
            let outer = holder.path.iter().any(|a| std::ptr::eq(*a, *body));
            Some(outer && !holder_modifiers(member).iter().any(|m| m == "static"))
        })
        .unwrap_or(false)
}

fn declares_field(member: &SyntaxNode, field: &str) -> bool {
    member.child("memberDeclaration")
        .and_then(|m| m.child("fieldDeclaration"))
        .into_iter()
        .flat_map(|declaration| descendants(declaration, "variableDeclaratorId"))
        .any(|id| name(id) == field)
}

/// Whether the parameter `name` belongs to a constructor rather than a lambda or a method.
fn is_constructor_parameter(at: &Visit<'_>, parameter: &str) -> bool {
    at.ancestors.iter().rev().find_map(|a| match a.kind.as_str() {
        "lambdaExpression" | "methodDeclaration" | "constructorDeclaration" => {
            let parameters = a.child("formalParameters").or_else(|| a.child("lambdaParameters"))?;
            let declares = all_descendants(parameters).into_iter().any(|n| n.kind == "identifier" && text(n) == parameter);
            declares.then(|| a.kind == "constructorDeclaration")
        }
        _ => None,
    }) == Some(true)
}

/// An unqualified call of a method that the class has only as an instance method.
fn calls_instance_method(holder: &Holder<'_>, call: &Visit<'_>) -> bool {
    let bare = call.parent().is_some_and(|p| p.children.len() == 1);
    let called = name(call.node);
    let own_members = call
        .ancestors
        .iter()
        .rev()
        .filter(|a| a.kind == "classBody")
        .find(|body| kids(body, MEMBER).into_iter().any(|m| declares_method(m, &called).is_some()));
    bare && own_members.is_some_and(|body| {
        holder.path.iter().any(|a| std::ptr::eq(*a, *body))
            && kids(body, MEMBER).into_iter().filter_map(|m| declares_method(m, &called)).all(|is_static| !is_static)
    })
}

/// Whether the member declares the method, and if so whether it is static.
fn declares_method(member: &SyntaxNode, method: &str) -> Option<bool> {
    let declared = member.child("memberDeclaration")?.children.first()?;
    let plain = declared.child("methodDeclaration").unwrap_or(declared);
    (plain.kind == "methodDeclaration" && name(plain) == method).then(|| holder_modifiers(member).iter().any(|m| m == "static"))
}
