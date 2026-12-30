//! `toLowerCase()` and `toUpperCase()` with no `Locale`, leaving out the calls of a method of that
//! name that a type of the same file declares.

use super::jnodes::{kid, kids};
use super::support::{FindBoxed, Hit, all_descendants};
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
        let owner = kid(ty, "identifier").map(text).unwrap_or_default();
        let body = kid(ty, "classBody").or_else(|| kid(ty, "recordBody"));
        let methods = body
            .into_iter()
            .flat_map(|b| kids(b, "classBodyDeclaration"))
            .filter_map(|member| kid(kid(member, "memberDeclaration")?, "methodDeclaration"));
        for method in methods {
            let name = kid(method, "identifier").map(text).unwrap_or_default();
            let takes_nothing = kid(method, "formalParameters").is_some_and(|p| text(p) == "()");
            if takes_nothing && CONVERSIONS.contains(&name.as_str()) {
                found.insert(format!("{owner}.{name}"));
            }
        }
    }
    found
}

/// The written type of each declaration of `name` in the file.
fn types_of(root: &SyntaxNode, name: &str) -> BTreeSet<String> {
    all_descendants(root)
        .into_iter()
        .filter(|n| DECLARATIONS.contains(&n.kind.as_str()))
        .filter(|n| all_descendants(n).iter().any(|id| id.kind == "variableDeclaratorId" && text(id) == name))
        .map(|n| kid(n, "typeType").map(text).unwrap_or_default())
        .collect()
}

pub fn case_without_locale() -> FindBoxed {
    Box::new(|root, _| {
        let own = declared(root);
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| {
                let name = kid(v.node, "identifier").map(text).unwrap_or_default();
                let bare = kid(v.node, "arguments").is_some_and(|a| text(a) == "()");
                if !bare || !CONVERSIONS.contains(&name.as_str()) {
                    return false;
                }
                let receiver = v.parent().and_then(|call| kid(call, "expression")).map(text);
                // Every declaration of the receiver is of a type that has its own method.
                let types = receiver.map(|r| types_of(root, &r)).unwrap_or_default();
                types.is_empty() || !types.iter().all(|ty| own.contains(&format!("{ty}.{name}")))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
