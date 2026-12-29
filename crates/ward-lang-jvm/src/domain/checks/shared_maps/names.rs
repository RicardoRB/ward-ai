//! Which class of the file a name stands for, and which class declares a field.
use super::super::jnodes::{kid, kids, name};
use super::super::style_nodes::{TYPE_KINDS, call_name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

pub(super) const BODIES: [&str; 3] = ["classBody", "enumBodyDeclarations", "recordBody"];
pub(super) const MEMBER: &str = "classBodyDeclaration";

/// The type declaration of the file that `path`, such as `Outer.Lookup`, names at a place with
/// these ancestors: its first part is the nearest type around the place or declared in one, or else
/// a top-level type.
pub(in crate::domain::checks) fn type_named<'a>(ancestors: &[&'a SyntaxNode], path: &str) -> Option<&'a SyntaxNode> {
    let mut parts = path.split('.');
    let first = parts.next()?;
    let around = ancestors.iter().rev().copied().filter(|a| TYPE_KINDS.contains(&a.kind.as_str())).find_map(|declaration| {
        if name(declaration) == first { Some(declaration) } else { member_type(declaration, first) }
    });
    let found = around.or_else(|| top_type(ancestors.first().copied()?, first))?;
    parts.try_fold(found, member_type)
}

fn top_type<'a>(root: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    root.children
        .iter()
        .flat_map(|declaration| declaration.children.iter())
        .find(|d| TYPE_KINDS.contains(&d.kind.as_str()) && name(d) == wanted)
}

fn member_type<'a>(declaration: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    declaration
        .children
        .iter()
        .filter(|c| BODIES.contains(&c.kind.as_str()))
        .flat_map(|body| body.children.iter())
        .flat_map(|member| member.children.iter())
        .flat_map(|holder| holder.children.iter())
        .find(|d| TYPE_KINDS.contains(&d.kind.as_str()) && name(d) == wanted)
}

/// Whether `receiver` selects the object or the class whose body is `body`: `this` inside it, the
/// name of its class, or `Class.this`.
pub(super) fn names_holder(visit: &Visit<'_>, receiver: &str, body: &SyntaxNode) -> bool {
    if receiver == "this" {
        let nearest = visit.ancestors.iter().rev().find(|a| BODIES.contains(&a.kind.as_str()));
        return nearest.is_some_and(|nearest| std::ptr::eq(*nearest, body));
    }
    let class = receiver.strip_suffix(".this").unwrap_or(receiver);
    type_named(&visit.ancestors, class).is_some_and(|declaration| declaration.children.iter().any(|child| std::ptr::eq(child, body)))
}

/// A method of a class of the file, by where its class body starts and its name.
pub(super) type MethodKey = (usize, String);

/// The class body of the file that declares the method `method` that `receiver::method` or
/// `receiver.method(..)` means at a place with these ancestors: the nearest one with no receiver,
/// else the one of `this` or of the named type. Another receiver is an object of an unknown class.
pub(super) fn method_owner<'a>(ancestors: &[&'a SyntaxNode], receiver: Option<&str>, method: &str) -> Option<&'a SyntaxNode> {
    let mut around = ancestors.iter().rev().copied().filter(|a| BODIES.contains(&a.kind.as_str()));
    let body = match receiver {
        None => around.find(|body| !methods_named(body, method).is_empty()),
        Some("this") => around.next(),
        Some(written) => body_of(type_named(ancestors, written.strip_suffix(".this").unwrap_or(written))?),
    };
    body.filter(|body| !methods_named(body, method).is_empty())
}

pub(super) fn body_of(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    declaration.children.iter().find(|c| BODIES.contains(&c.kind.as_str()))
}

/// The methods of `body` named `method`.
pub(super) fn methods_named<'a>(body: &'a SyntaxNode, method: &str) -> Vec<&'a SyntaxNode> {
    kids(body, MEMBER)
        .into_iter()
        .filter_map(|member| kid(member, "memberDeclaration").and_then(|m| m.children.first()))
        .map(|declared| kid(declared, "methodDeclaration").unwrap_or(declared))
        .filter(|declared| declared.kind == "methodDeclaration" && name(declared) == method)
        .collect()
}

/// The class body and name of the method of the file that a call reaches.
pub(super) fn called_method<'a>(call: &Visit<'a>) -> Option<(&'a SyntaxNode, String)> {
    let parent = call.parent()?;
    let receiver = match parent.children.as_slice() {
        [receiver, dot, _] if dot.kind == "'.'" => Some(text(receiver)),
        _ => None,
    };
    let method = call_name(call.node);
    let body = method_owner(&call.ancestors, receiver.as_deref(), &method)?;
    Some((body, method))
}

/// The innermost class body around `visit` that declares a field `field`.
pub(super) fn declaring_body<'a>(visit: &Visit<'a>, field: &str) -> Option<&'a SyntaxNode> {
    visit
        .ancestors
        .iter()
        .rev()
        .copied()
        .filter(|a| BODIES.contains(&a.kind.as_str()))
        .find(|body| declared_field(body, field).is_some())
}

/// The member of `body` that declares the field, with its declarator.
pub(super) fn declared_field<'a>(body: &'a SyntaxNode, field: &str) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    kids(body, MEMBER).into_iter().find_map(|member| {
        let declaration = kid(member, "memberDeclaration").and_then(|m| kid(m, "fieldDeclaration"))?;
        let declarators = kid(declaration, "variableDeclarators").map(|list| kids(list, "variableDeclarator")).unwrap_or_default();
        let found = declarators.into_iter().find(|d| kid(d, "variableDeclaratorId").is_some_and(|id| name(id) == field))?;
        Some((member, found))
    })
}
