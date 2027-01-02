//! `compareTo`, `equals` and `hashCode` that break what the type promises.
use crate::domain::checks::node_readers::{identifier_span, classes};
use crate::domain::tree_shapes::BINARY_PARTS;
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    holder_modifiers, kid, kids, members_of, name,
    parameter_types,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// Nodes that open a new class body, where `super` and the fields mean something else.
const BODIES: [&str; 7] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
    "classCreatorRest",
    "enumConstant",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- a class that says less than it is ----

fn implements_comparable(class: &SyntaxNode) -> bool {
    let mut after_implements = false;
    for child in &class.children {
        if child.kind == "'implements'" {
            after_implements = true;
        } else if after_implements && child.kind == "typeList" {
            return kids(child, "typeType").into_iter().any(|t| {
                let written = text(t);
                written == "Comparable"
                    || written.starts_with("Comparable<")
                    || written.starts_with("java.lang.Comparable")
            });
        }
    }
    false
}

/// Whether the only parameter of `method` is of `class`, or of `Object`: only then would declaring
/// `Comparable` make the method the one that sorting calls.
fn takes_its_own_class(method: &SyntaxNode, class: &SyntaxNode) -> bool {
    let own = name(class);
    matches!(parameter_types(method).as_slice(), [only] if {
        let written = only.split('<').next().unwrap_or_default();
        written == own || written == "Object"
    })
}

/// A `compareTo(T)` returning `int` in a class that does not implement `Comparable` and has no
/// superclass that could.
pub fn missing_implements_comparable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            if kid(class, "'extends'").is_some() || implements_comparable(class) {
                continue;
            }
            for member in members_of(class) {
                let method = member.node;
                let compares = method.kind == members::METHOD
                    && name(method) == "compareTo"
                    && takes_its_own_class(method, class)
                    && kid(method, "typeTypeOrVoid").is_some_and(|t| text(t) == "int")
                    && !holder_modifiers(member.holder).iter().any(|m| m == "static" || m == "private");
                if compares {
                    hits.push(Hit::at(identifier_span(method)));
                }
            }
        }
        hits
    })
}

fn super_calls<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if BODIES.contains(&child.kind.as_str()) {
            continue;
        }
        if child.kind == "expression"
            && child.children.len() == BINARY_PARTS
            && text(&child.children[0]) == "super"
            && child.children[1].kind == "'.'"
            && child.children[2].kind == "methodCall"
        {
            out.push(&child.children[2]);
        }
        super_calls(child, out);
    }
}

/// A call of `super.equals` or `super.hashCode` in a class that extends nothing, so it reaches
/// `Object` and compares identity.
pub fn super_call_to_object_method() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            if kid(class, "'extends'").is_some() {
                continue;
            }
            let mut calls = Vec::new();
            if let Some(body) = kid(class, members::CLASS_BODY) {
                super_calls(body, &mut calls);
            }
            hits.extend(
                calls
                    .into_iter()
                    .filter(|call| matches!(name(call).as_str(), "equals" | "hashCode"))
                    .map(|call| Hit::with(call.span, name(call))),
            );
        }
        hits
    })
}

const SUBCLASS_OF_THROWABLE: &str = "^(?:[\\w.]*\\.)?\\w*(?:Exception|Error|Throwable)$";

/// An `equals` or `hashCode` in a class that extends an exception or error, by the name written.
pub fn throwable_equals_hash_code() -> FindBoxed {
    let throwable = regex(SUBCLASS_OF_THROWABLE);
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let Some(parent) = kid(class, "typeType") else {
                continue;
            };
            if kid(class, "'extends'").is_none() || !throwable.is_match(&text(parent)) {
                continue;
            }
            for member in members_of(class) {
                let method = member.node;
                let types = parameter_types(method);
                let declares = method.kind == members::METHOD
                    && match name(method).as_str() {
                        "equals" => types.len() == 1 && types[0].ends_with("Object"),
                        "hashCode" => types.is_empty(),
                        _ => false,
                    };
                if declares {
                    hits.push(Hit::with(identifier_span(method), name(method)));
                }
            }
        }
        hits
    })
}
