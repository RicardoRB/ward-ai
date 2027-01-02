//! A class whose static field holds an instance of a nested subclass, so that the two classes
//! need each other to initialize.

use crate::domain::checks::jnodes::{holder_modifiers, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const CLASS: &str = "classDeclaration";

/// The nested type a member declares.
fn nested_type(member: &SyntaxNode) -> Option<&SyntaxNode> {
    member.child("memberDeclaration")?.children.iter().find(|c| c.kind.ends_with("Declaration") && c.child("identifier").is_some() && c.kind != "methodDeclaration")
}

/// The type names of the objects the static fields of the class are initialized with.
fn created_statically(members: &[&SyntaxNode]) -> Vec<String> {
    members
        .iter()
        .filter(|member| holder_modifiers(member).iter().any(|m| m == "static"))
        .filter_map(|member| member.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration")))
        .filter_map(|field| field.child("variableDeclarators"))
        .flat_map(|list| kids(list, "variableDeclarator"))
        .filter_map(|one| one.child("variableInitializer").and_then(|v| v.child("expression")))
        .filter_map(|value| value.child("creator").and_then(|c| c.child("createdName")))
        .filter_map(|name| name.child("identifier").map(text))
        .collect()
}

fn extends(class: &SyntaxNode, parent: &str) -> bool {
    let written = class.child("typeType").map(text).unwrap_or_default();
    written.split('<').next() == Some(parent)
}

/// Whether only the code of the top-level class itself can name `subclass`, so no thread can start
/// to initialize it without initializing that class first.
fn only_the_class_names_it(visit: &Visit, member: &SyntaxNode, members: &[&SyntaxNode], subclass: &str) -> bool {
    let top_level = !visit.ancestors.iter().any(|a| a.kind.ends_with("Body"));
    let private = holder_modifiers(member).iter().any(|m| m == "private");
    let named_by_another = members
        .iter()
        .filter(|other| !std::ptr::eq(**other, member))
        .filter_map(|other| nested_type(other))
        .any(|other| all_descendants(other).iter().any(|n| n.kind == "IDENTIFIER" && text(n) == subclass));
    top_level && private && !named_by_another
}

fn deadlocks(visit: &Visit) -> bool {
    let Some(class) = visit.node.child("identifier").map(text) else {
        return false;
    };
    let members = visit.node.child("classBody").map(|body| kids(body, "classBodyDeclaration")).unwrap_or_default();
    let created = created_statically(&members);
    members.iter().any(|member| {
        let nested = nested_type(member).filter(|n| n.kind == CLASS && extends(n, &class));
        let name = nested.and_then(|n| n.child("identifier")).map(text);
        name.is_some_and(|name| created.contains(&name) && !only_the_class_names_it(visit, member, &members, &name))
    })
}

pub fn class_initialization_deadlock() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(deadlocks)
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
