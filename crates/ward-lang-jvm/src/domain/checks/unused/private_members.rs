//! Checks on private members the file never uses.
use crate::domain::checks::field_accesses::{FieldAccesses, PERSISTENCE_ANNOTATIONS, PERSISTENCE_PACKAGES, Use, lombok_annotations, uses_fields};
use crate::domain::checks::jsyntax::{annotations_of, class_members, method_of, name_of, parameter_count, type_modifiers};
use crate::domain::checks::jnodes::annotation_simple_name;
use crate::domain::checks::library_names::from_packages;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::cell::LazyCell;
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const FRAMEWORK_ANNOTATIONS: [&str; 4] = ["Deprecated", "PostConstruct", "PreDestroy", "Include"];
const SERIALIZATION: [&str; 5] = [
    "readObject",
    "readObjectNoData",
    "writeObject",
    "readResolve",
    "writeReplace",
];

fn called_names(root: &SyntaxNode) -> BTreeSet<String> {
    let nodes = all_descendants(root);
    let mut names: BTreeSet<String> = nodes
        .iter()
        .filter(|n| n.kind == "methodCall")
        .flat_map(|call| call.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect();
    for node in &nodes {
        let after = node
            .children
            .iter()
            .position(|c| c.kind == "'::'")
            .map(|at| &node.children[at + 1..]);
        if let Some(name) = after.and_then(|rest| rest.iter().find(|p| p.kind == "identifier")) {
            names.insert(text(name));
        }
    }
    names
}

fn is_method_source(annotation: &SyntaxNode) -> bool {
    let written = text(annotation);
    let name = written.split('(').next().unwrap_or(&written);
    name.rsplit('.').next().unwrap_or(name).replace('@', "") == "MethodSource"
}

fn method_sources(root: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "annotation" && is_method_source(n))
        .flat_map(all_descendants)
        .filter(|n| n.kind == "STRING_LITERAL")
        .map(|n| {
            let written = text(n).replace('"', "");
            written
                .split_once('#')
                .map_or(written.clone(), |(_, after)| after.to_owned())
                .replace("()", "")
        })
        .collect()
}

/// A `@MethodSource` without a value names the factory after the test method itself.
fn implicit_sources(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|k| k == "classBody")
        .into_iter()
        .flat_map(|visit| class_members(visit.node))
        .filter(|member| annotations_of(member).contains("MethodSource"))
        .filter_map(|member| method_of(member))
        .map(name_of)
        .collect()
}

fn is_private(member: &SyntaxNode) -> bool {
    member
        .children
        .iter()
        .any(|c| c.kind == "modifier" && text(c) == "private")
}

/// A private method no call or method reference of the file names.
pub fn unused_private_method() -> FindBoxed {
    Box::new(|root, _| {
        let called = called_names(root);
        let mut sources = method_sources(root);
        sources.extend(implicit_sources(root));
        visits(root, &|k| k == "classBody")
            .into_iter()
            .flat_map(|visit| class_members(visit.node))
            .filter(|member| is_private(member))
            .filter(|member| {
                annotations_of(member).is_disjoint(
                    &FRAMEWORK_ANNOTATIONS
                        .iter()
                        .map(|a| (*a).to_owned())
                        .collect(),
                )
            })
            .filter_map(|member| method_of(member))
            .filter(|method| {
                let name = name_of(method);
                !called.contains(&name)
                    && !SERIALIZATION.contains(&name.as_str())
                    && !(parameter_count(method) == 0 && sources.contains(&name))
            })
            .map(|method| Hit::with(method.span, name_of(method)))
            .collect()
    })
}

fn identifiers(node: &SyntaxNode, name: &str) -> usize {
    let is_named = |n: &SyntaxNode| n.kind == "identifier" && text(n) == name;
    usize::from(is_named(node))
        + all_descendants(node)
            .into_iter()
            .filter(|n| is_named(n))
            .count()
}

/// How often a file names each identifier.
fn identifier_counts(root: &SyntaxNode) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for node in all_descendants(root).into_iter().filter(|n| n.kind == "identifier") {
        *counts.entry(text(node)).or_default() += 1;
    }
    counts
}

/// Whether the file names the field more often than the class's own accesses do.
fn named_elsewhere(
    named: &HashMap<String, usize>,
    name: &str,
    accesses: &[&crate::domain::checks::field_accesses::Access<'_>],
) -> bool {
    let own: usize = accesses.iter().map(|a| identifiers(a.node, name)).sum();
    named.get(name).copied().unwrap_or_default() > own + 1
}

/// Whether a persistence provider reads the fields of the class by reflection.
fn persisted(root: &SyntaxNode, class: &Visit) -> bool {
    type_modifiers(class).iter().filter(|word| word.starts_with('@')).any(|word| {
        PERSISTENCE_ANNOTATIONS.contains(&annotation_simple_name(word)) && from_packages(root, word, &PERSISTENCE_PACKAGES)
    })
}

/// A private field never read (`unread`) or never touched (`unused`). The fields that a persistence
/// provider stores are left alone.
pub fn unused_private_field(unread: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        let named = LazyCell::new(|| identifier_counts(root));
        for visit in visits(root, &|k| k == "classDeclaration") {
            let annotations = lombok_annotations(&visit);
            if uses_fields(&annotations) {
                continue;
            }
            let persisted = persisted(root, &visit);
            let accesses = FieldAccesses::of(visit.node);
            for field in accesses
                .fields
                .iter()
                .filter(|f| f.is_private && !f.annotated && f.name != "serialVersionUID")
                // The provider stores every field of an entity but the static and transient ones.
                .filter(|f| !persisted || f.is_static || f.modifiers.iter().any(|m| m == "transient"))
            {
                let own = accesses.accesses_to(&field.name);
                let read = own.iter().any(|a| a.usage == Use::Read);
                let touched = field.initializer.is_set() || !own.is_empty();
                let flagged = if unread { touched && !read } else { !touched };
                if flagged && !named_elsewhere(&named, &field.name, &own) {
                    hits.push(Hit::with(field.declarator.span, field.name.clone()));
                }
            }
        }
        hits
    })
}
