//! Constructors that a class does not need or should hide.
use crate::domain::checks::jnodes::{annotation_simple_name, holder_modifiers, kid, members_of, name};
use crate::domain::checks::jsyntax::{annotations_of, type_modifiers, types};
use crate::domain::checks::library_names::from_packages;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const ACCESS: [&str; 3] = ["public", "protected", "private"];

fn access(words: &[String]) -> String {
    words
        .iter()
        .find(|w| ACCESS.contains(&w.as_str()))
        .cloned()
        .unwrap_or_default()
}

fn only_constructor(body: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut found = body.children.iter().filter(|member| {
        member.kind == members::MEMBER
            && members::declaration(member).is_some_and(|d| d.kind == members::CONSTRUCTOR)
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn is_default(member: &SyntaxNode, type_kind: &str, wrapper: &[String]) -> bool {
    let Some(constructor) = members::declaration(member) else {
        return false;
    };
    let written = text(constructor);
    let Some(open) = written.find('(') else {
        return false;
    };
    let rest = &written[open..];
    let plain = rest
        .strip_prefix("()")
        .is_some_and(|body| body == "{}" || body == "{super();}");
    let own = access(&holder_modifiers(member));
    let matches = if type_kind == "enumDeclaration" {
        own.is_empty() || own == "private"
    } else {
        own == access(wrapper)
    };
    plain && annotations_of(member).is_empty() && matches
}

/// A constructor that does what the compiler's default constructor does.
pub fn unnecessary_constructor() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration" || k == "enumDeclaration")
            .into_iter()
            .filter_map(|visit| {
                let body = visit
                    .node
                    .children
                    .iter()
                    .find(|c| c.kind == "classBody" || c.kind == "enumBodyDeclarations")?;
                let member = only_constructor(body)?;
                is_default(member, &visit.node.kind, &type_modifiers(&visit))
                    .then(|| Hit::at(member.span))
            })
            .collect()
    })
}

fn unwrapped(declaration: &SyntaxNode) -> &SyntaxNode {
    if declaration.kind.starts_with("generic") {
        declaration.children.last().unwrap_or(declaration)
    } else {
        declaration
    }
}

fn is_utility(type_node: &SyntaxNode) -> bool {
    let all = members_of(type_node);
    let static_member =
        |m: &crate::domain::checks::jnodes::Member| holder_modifiers(m.holder).iter().any(|w| w == "static");
    let kind = |m: &crate::domain::checks::jnodes::Member| unwrapped(m.node).kind.as_str().to_owned();
    let code: Vec<_> = all
        .iter()
        .filter(|m| matches!(kind(m).as_str(), "methodDeclaration" | "fieldDeclaration"))
        .collect();
    let has_static = code.iter().any(|m| static_member(m));
    let has_instance = code.iter().any(|m| !static_member(m));
    let constructors: Vec<_> = all
        .iter()
        .filter(|m| kind(m) == members::CONSTRUCTOR)
        .collect();
    let inner = all
        .iter()
        .any(|m| kind(m) == "classDeclaration" && !static_member(m));
    has_static
        && !has_instance
        && !inner
        && (constructors.is_empty()
            || constructors
            .iter()
            .any(|c| !holder_modifiers(c.holder).iter().any(|w| w == "private")))
}

/// Whether an ignored annotation of this simple name is the one meant: the default,
/// `SpringBootApplication`, is that of Spring Boot, not a class of the project.
fn names_it(root: &SyntaxNode, written: &str) -> bool {
    annotation_simple_name(written) != "SpringBootApplication"
        || from_packages(root, written, &["org.springframework.boot.autoconfigure"])
}

/// A utility class whose constructor is not hidden.
pub fn hide_utility_class_constructor(ignored: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        types(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
            .filter(|v| {
                let words = type_modifiers(v);
                let annotated = words
                    .iter()
                    .filter(|w| w.starts_with('@'))
                    .any(|w| ignored.contains(annotation_simple_name(w)) && names_it(root, w));
                !annotated
                    && kid(v.node, "'extends'").is_none()
                    && !words.iter().any(|w| w == "private")
                    && is_utility(v.node)
            })
            .map(|v| Hit::with(v.node.span, name(v.node)))
            .collect()
    })
}
