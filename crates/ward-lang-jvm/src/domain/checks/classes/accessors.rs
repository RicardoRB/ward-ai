//! Synthetic accessors of private nested members before Java 11, and imports from forbidden packages.
use crate::domain::checks::jnodes::{holder_modifiers, kid, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const NESTMATES: usize = 11;

fn applies(release: usize) -> bool {
    release > 0 && release < NESTMATES
}

fn nested_classes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut nested = Vec::new();
    for visit in visits(root, &|k| k == "classBody") {
        for member in members::members(visit.node) {
            if let Some(declaration) =
                members::declaration(member).filter(|d| d.kind == "classDeclaration")
            {
                nested.push(declaration);
            }
        }
    }
    nested
}

fn private_members(nested: &SyntaxNode) -> Vec<&SyntaxNode> {
    members::body(nested)
        .map(|body| {
            members::members(body)
                .into_iter()
                .filter(|m| holder_modifiers(m).iter().any(|x| x == "private"))
                .collect()
        })
        .unwrap_or_default()
}

fn inside(nested: &SyntaxNode, span: &Span) -> bool {
    span.start_offset() >= nested.span.start_offset()
        && span.end_offset() <= nested.span.end_offset()
}

fn first_identifier(node: &SyntaxNode) -> String {
    kid(node, "identifier").map(text).unwrap_or_default()
}

fn private_method_names(nested: &SyntaxNode) -> BTreeSet<String> {
    private_members(nested)
        .into_iter()
        .filter_map(members::declaration)
        .filter(|d| d.kind == members::METHOD)
        .map(first_identifier)
        .collect()
}

/// A call of a private method of a nested class from outside it, before Java 11.
pub fn accessor_method_generation(release: usize) -> FindBoxed {
    Box::new(move |root, _| {
        if !applies(release) {
            return Vec::new();
        }
        let calls: Vec<&SyntaxNode> = all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "methodCall")
            .collect();
        let mut hits = Vec::new();
        for nested in nested_classes(root) {
            let names = private_method_names(nested);
            hits.extend(
                calls
                    .iter()
                    .filter(|call| {
                        names.contains(&first_identifier(call)) && !inside(nested, &call.span)
                    })
                    .map(|call| Hit::with(call.span, first_identifier(call))),
            );
        }
        hits
    })
}

fn has_private_constructor(nested: &SyntaxNode) -> bool {
    private_members(nested)
        .into_iter()
        .any(|m| members::declaration(m).is_some_and(|d| d.kind == members::CONSTRUCTOR))
}

fn created_name(creator: &SyntaxNode) -> String {
    all_descendants(creator)
        .into_iter()
        .find(|n| n.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}

/// A `new` of a nested class with a private constructor from outside it, before Java 11.
pub fn accessor_class_generation(release: usize) -> FindBoxed {
    Box::new(move |root, _| {
        if !applies(release) {
            return Vec::new();
        }
        let creators: Vec<&SyntaxNode> = all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "creator")
            .collect();
        let mut hits = Vec::new();
        for nested in nested_classes(root)
            .into_iter()
            .filter(|n| has_private_constructor(n))
        {
            let class = name(nested);
            hits.extend(
                creators
                    .iter()
                    .filter(|c| created_name(c) == class && !inside(nested, &c.span))
                    .map(|c| Hit::with(c.span, class.clone())),
            );
        }
        hits
    })
}

fn trimmed(written: &str, prefix: &str) -> String {
    let body = written.strip_prefix(prefix).unwrap_or(written);
    body.strip_suffix(';').unwrap_or(body).to_owned()
}

fn imported_name(imported: &SyntaxNode) -> String {
    let written = text(imported);
    let bare = written.strip_prefix("importstatic").unwrap_or(&written);
    trimmed(bare, "import")
}

/// An import from one of the listed packages by a file outside it.
pub fn package_coupling(packages: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        if packages.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for unit in visits(root, &|k| k == "compilationunit") {
            let own = unit
                .node
                .children
                .iter()
                .find(|c| c.kind == "packageDeclaration")
                .map(|c| trimmed(&text(c), "package"))
                .unwrap_or_default();
            for imported in unit
                .node
                .children
                .iter()
                .filter(|c| c.kind == "importDeclaration")
            {
                let written = imported_name(imported);
                let outside = packages
                    .iter()
                    .filter(|p| written.starts_with(&format!("{p}.")))
                    .any(|p| own != *p && !own.starts_with(&format!("{p}.")));
                if outside {
                    hits.push(Hit::with(imported.span, written));
                }
            }
        }
        hits
    })
}
