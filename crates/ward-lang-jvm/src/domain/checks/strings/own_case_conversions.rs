//! `toLowerCase()` and `toUpperCase()` with no `Locale`, leaving out the calls of a method of that
//! name that a type of the same file declares.

use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CONVERSIONS: [&str; 2] = ["toLowerCase", "toUpperCase"];
const DECLARATIONS: [&str; 3] = ["fieldDeclaration", "localVariableDeclaration", "formalParameter"];

/// The `type.method` pairs of the conversions that a type of the file declares without parameters.
fn declared(root: &SyntaxNode) -> BTreeSet<String> {
    let types = all_descendants(root)
        .into_iter()
        .filter(|n| matches!(n.kind.as_str(), "classDeclaration" | "recordDeclaration"));
    let mut found = BTreeSet::new();
    for ty in types {
        let owner = ty.child("identifier").map(text).unwrap_or_default();
        let body = ty.child("classBody").or_else(|| ty.child("recordBody"));
        let methods = body
            .into_iter()
            .flat_map(|b| kids(b, "classBodyDeclaration"))
            .filter_map(|member| member.child("memberDeclaration")?.child("methodDeclaration"));
        for method in methods {
            let name = method.child("identifier").map(text).unwrap_or_default();
            let takes_nothing = method.child("formalParameters").is_some_and(|p| text(p) == "()");
            if takes_nothing && CONVERSIONS.contains(&name.as_str()) {
                found.insert(format!("{owner}.{name}"));
            }
        }
    }
    found
}

/// Whether `node`, without the statements and members nested in it, declares `name`.
fn declarations<'a>(node: &'a SyntaxNode, name: &str) -> Vec<&'a SyntaxNode> {
    let holders: Vec<&SyntaxNode> = match node.kind.as_str() {
        "block" => kids(node, "blockStatement"),
        "classBody" | "recordBody" => kids(node, "classBodyDeclaration")
            .into_iter()
            .filter_map(|member| member.child("memberDeclaration"))
            .collect(),
        "methodDeclaration" | "constructorDeclaration" => kids(node, "formalParameters"),
        _ => Vec::new(),
    };
    holders
        .into_iter()
        .flat_map(|holder| std::iter::once(holder).chain(all_descendants(holder)))
        .filter(|n| DECLARATIONS.contains(&n.kind.as_str()))
        .filter(|n| {
            // A `var` declaration holds its name directly, with no declarator.
            n.child("identifier").is_some_and(|id| text(id) == name)
                || all_descendants(n).iter().any(|id| id.kind == "variableDeclaratorId" && text(id) == name)
        })
        .collect()
}

/// Whether a construct between the call and the declaration may give `name` another meaning: a
/// lambda, a loop, a `catch`, a `try` header or a pattern that mentions it.
fn may_rebind(node: &SyntaxNode, name: &str) -> bool {
    let header = |n: &SyntaxNode| {
        std::iter::once(n)
            .chain(all_descendants(n))
            .any(|id| id.kind == "IDENTIFIER" && text(id) == name)
    };
    match node.kind.as_str() {
        "lambdaExpression" => kids(node, "lambdaParameters").into_iter().any(header),
        "catchClause" => kids(node, "identifier").into_iter().any(header),
        "statement" => node
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "forControl" | "resourceSpecification"))
            .any(header),
        "methodDeclaration" => all_descendants(node)
            .into_iter()
            .filter(|n| n.children.iter().any(|c| c.kind == "'instanceof'") || n.kind == "casePattern")
            .filter_map(|n| n.children.last())
            .any(header),
        _ => false,
    }
}

/// The written type of `name` where it is used, if the nearest declaration of it says one.
fn type_at(ancestors: &[&SyntaxNode], name: &str) -> Option<String> {
    for node in ancestors.iter().rev() {
        if may_rebind(node, name) {
            return None;
        }
        if let [declaration, ..] = declarations(node, name).as_slice() {
            return declaration.child("typeType").map(text);
        }
    }
    None
}

pub fn case_without_locale() -> FindBoxed {
    Box::new(|root, _| {
        let own = declared(root);
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| {
                let name = v.node.child("identifier").map(text).unwrap_or_default();
                let bare = v.node.child("arguments").is_some_and(|a| text(a) == "()");
                if !bare || !CONVERSIONS.contains(&name.as_str()) {
                    return false;
                }
                let receiver = v.parent().and_then(|call| call.child("expression")).map(text);
                let ty = receiver.and_then(|r| type_at(&v.ancestors, &r));
                ty.is_none_or(|ty| !own.contains(&format!("{ty}.{name}")))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
