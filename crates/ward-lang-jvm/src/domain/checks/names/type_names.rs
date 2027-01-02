//! Names of types, type parameters and variables that mislead.
use crate::domain::checks::node_readers::{has, declared_ids};
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CONTEXTUAL_KEYWORDS: [&str; 16] = [
    "exports", "module", "non-sealed", "open", "opens", "permits", "provides", "record", "requires", "sealed", "to",
    "transitive", "uses", "var", "with", "yield",
];

/// A type named like a contextual keyword, or a method named `yield`.
pub fn named_like_contextual_keyword() -> FindBoxed {
    Box::new(|root, _| {
        let kinds = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "methodDeclaration"];
        visits(root, &|k| kinds.contains(&k))
            .into_iter()
            .filter_map(|v| {
                let name = v.node.child("identifier")?;
                let word = text(name);
                let flagged = if v.node.kind == "methodDeclaration" {
                    word == "yield"
                } else {
                    CONTEXTUAL_KEYWORDS.contains(&word.as_str())
                };
                flagged.then(|| Hit::with(name.span, word))
            })
            .collect()
    })
}

/// A type named by one capital letter and an optional digit, as a type parameter is.
pub fn class_named_like_type_parameter() -> FindBoxed {
    Box::new(|root, _| {
        let kinds = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration"];
        visits(root, &|k| kinds.contains(&k))
            .into_iter()
            .filter_map(|v| v.node.child("identifier"))
            .filter(|name| {
                let word = text(name);
                let mut chars = word.chars();
                chars.next().is_some_and(|c| c.is_ascii_uppercase())
                    && chars.as_str().chars().all(|c| c.is_ascii_digit())
                    && chars.as_str().len() <= 1
            })
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

fn well_named_type_parameter(word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    let rest = chars.as_str();
    if !first.is_ascii_uppercase() {
        return false;
    }
    if rest.is_empty() || (rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit())) {
        return true;
    }
    rest.ends_with('T') && rest.len() > 1 && word.chars().all(char::is_alphanumeric) && word.chars().any(char::is_lowercase)
}

/// A type parameter named neither `T`, `T2` nor in the form `RequestT`.
pub fn type_parameter_naming() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "typeParameter")
            .into_iter()
            .filter_map(|v| v.node.child("identifier"))
            .filter(|name| !well_named_type_parameter(&text(name)))
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

fn simple_type_name(ty: &SyntaxNode) -> Option<String> {
    if has(ty, "'['") || ty.child("primitiveType").is_some() {
        return None;
    }
    let spelled = text(ty);
    let bare = spelled.split('<').next().unwrap_or_default();
    bare.rsplit('.').next().map(str::to_owned)
}

/// A variable named exactly like its type, as in `Foo Foo`.
pub fn variable_name_same_as_type() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter"))
            .into_iter()
            .map(|v| v.node)
            .flat_map(|d| {
                let ty = d.child("typeType").and_then(simple_type_name);
                declared_ids(d)
                    .into_iter()
                    .filter(move |id| ty.as_deref().is_some_and(|t| id.child("identifier").is_some_and(|n| text(n) == t)))
            })
            .map(|id| Hit::at(id.span))
            .collect()
    })
}

fn type_parameter_names(declaration: &SyntaxNode) -> Vec<String> {
    declaration.child("typeParameters")
        .map(|list| kids(list, "typeParameter").into_iter().filter_map(|p| p.child("identifier")).map(text).collect())
        .unwrap_or_default()
}

fn holds_static(holder: &SyntaxNode) -> bool {
    holder.children.iter().any(|c| matches!(c.kind.as_str(), "modifier" | "classOrInterfaceModifier") && text(c) == "static")
}

/// A type parameter of an instance method named like a type parameter of an enclosing class.
pub fn type_parameter_shadowing() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "typeParameter")
            .into_iter()
            .filter_map(|v| {
                let [.., holder, _member, generic, list] = v.ancestors.as_slice() else {
                    return None;
                };
                let method = matches!(generic.kind.as_str(), "genericMethodDeclaration" | "genericConstructorDeclaration");
                if !method || list.kind != "typeParameters" || holds_static(holder) {
                    return None;
                }
                let name = v.node.child("identifier")?;
                let shadows = v.ancestors.iter().any(|a| {
                    matches!(a.kind.as_str(), "classDeclaration" | "interfaceDeclaration" | "recordDeclaration")
                        && type_parameter_names(a).contains(&text(name))
                });
                shadows.then(|| Hit::with(name.span, text(name)))
            })
            .collect()
    })
}
