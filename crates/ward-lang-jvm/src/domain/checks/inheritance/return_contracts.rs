//! Java checks on methods whose return value a contract fixes: `self()` and `getThis()` of a
//! builder, which return the object itself, and `CacheLoader.load`, which never returns `null`.
use crate::domain::checks::classes::class_contracts::superclass;
use crate::domain::checks::jnodes::{imported, members_of, methods_of, resolves};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPES: [&str; 2] = ["classDeclaration", "enumDeclaration"];

/// The `return` statements of a method body that are not inside a lambda or a nested class.
fn returns_of<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if matches!(child.kind.as_str(), "lambdaExpression" | "classBody") {
            continue;
        }
        if child.kind == "statement" && child.children.first().is_some_and(|c| c.kind == "'return'") {
            found.push(child);
        }
        returns_of(child, found);
    }
}

fn written_return(method: &SyntaxNode) -> Option<String> {
    method.child("typeTypeOrVoid").map(text)
}

/// A non-abstract instance method named `self` or `getThis`, with no parameter and the type of its
/// class as return type, that returns something other than `this`.
pub fn self_always_returns_this() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|k| TYPES.contains(&k)) {
            let Some(class_name) = class.node.child("identifier").map(text) else { continue };
            for member in members_of(class.node) {
                let named = member.node.child("identifier").is_some_and(|n| matches!(text(n).as_str(), "self" | "getThis"));
                let bare = member.node.child("formalParameters").is_some_and(|p| p.children.len() == 2);
                let own_type = written_return(member.node).is_some_and(|ty| ty == class_name);
                let is_static = member.holder.children.iter().any(|c| text(c) == "static");
                if member.node.kind != "methodDeclaration" || !named || !bare || !own_type || is_static {
                    continue;
                }
                let mut returns = Vec::new();
                returns_of(member.node, &mut returns);
                hits.extend(returns.into_iter().filter(|r| r.children.get(1).is_some_and(|e| text(e) != "this")).map(|r| Hit::at(r.span)));
            }
        }
        hits
    })
}

/// The class bodies that extend or create `CacheLoader`: named classes and anonymous ones.
fn loader_bodies(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let named = visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .filter(|v| superclass(v.node).as_deref() == Some("CacheLoader"))
        .filter_map(|v| v.node.child("classBody"));
    let anonymous = visits(root, &|k| k == "creator")
        .into_iter()
        .filter(|v| v.node.child("createdName").is_some_and(|n| n.child("identifier").is_some_and(|i| text(i) == "CacheLoader")))
        .filter_map(|v| v.node.child("classCreatorRest")?.child("classBody"));
    named.chain(anonymous).collect()
}

/// A `load` method of a `CacheLoader` that returns `null`, which the cache rejects at run time.
pub fn cache_loader_null() -> FindBoxed {
    Box::new(|root, _| {
        let imports = imported(root);
        let certain = resolves(&imports, "CacheLoader", "com.google.common.cache.CacheLoader");
        let mut hits = Vec::new();
        for body in loader_bodies(root) {
            for method in methods_of(body).into_iter().filter(|m| m.child("identifier").is_some_and(|n| text(n) == "load")) {
                let mut returns = Vec::new();
                returns_of(method, &mut returns);
                let nulls = returns.into_iter().filter(|r| r.children.get(1).is_some_and(|e| text(e) == "null"));
                hits.extend(nulls.map(|r| if certain { Hit::at(r.span) } else { Hit::at(r.span).low() }));
            }
        }
        hits
    })
}
