//! Overloads that take functional interfaces of the same arity in the same place, so a lambda passed
//! to them is ambiguous. The facts must show both interfaces, otherwise nothing is reported.
//! Some JDK interfaces with one abstract method say what an object can do with itself, not what a
//! caller hands over, and are never written as a lambda (the JDK does not mark them
//! `@FunctionalInterface`).
use crate::domain::checks::jnodes::{kid, methods_of, name, type_text};
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeMembers, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const OBJECT_CAPABILITIES: [&str; 4] = ["java.lang.Iterable", "java.lang.AutoCloseable", "java.io.Closeable", "java.lang.Comparable"];

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &["typeType", "classDeclaration"],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

fn parameter_types(method: &SyntaxNode) -> Vec<&SyntaxNode> {
    kid(method, "formalParameters")
        .map(|list| {
            visits(list, &|k| k == "formalParameter")
                .into_iter()
                .filter_map(|visit| kid(visit.node, "typeType"))
                .collect()
        })
        .unwrap_or_default()
}

/// The number of parameters of the one abstract method of an interface, none when it has not
/// exactly one.
fn arity(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<usize> {
    let capability = types.type_of(&node.span).is_some_and(|ty| OBJECT_CAPABILITIES.contains(&ty.name.as_str()));
    let interface = !capability && types.shape_of(&node.span).is_some_and(|s| s.kind == TypeKind::Interface);
    let members: &TypeMembers = types.members_of(&node.span).filter(|_| interface)?;
    let mut methods: Vec<_> = members
        .methods
        .iter()
        .chain(members.inherited_methods.iter())
        .filter(|m| m.is_abstract == Some(true) && !matches!(m.name.as_str(), "equals" | "hashCode" | "toString"))
        .collect();
    methods.dedup_by(|a, b| a.name == b.name && a.parameters == b.parameters);
    match methods.as_slice() {
        [only] => Some(only.parameters.len()),
        _ => None,
    }
}

/// Two methods of a class with one name and arity that differ only in one parameter, where both
/// types are functional interfaces with the same number of parameters: the later method.
pub fn functional_interface_clash() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        for class in visits(root, &|kind| kind == "classDeclaration") {
            let methods = methods_of(class.node);
            for (at, later) in methods.iter().enumerate().skip(1) {
                if methods[..at].iter().any(|earlier| clash(earlier, later, types)) {
                    found.push(later.span);
                }
            }
        }
        found
    })
}

fn clash(first: &SyntaxNode, second: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if name(first) != name(second) {
        return false;
    }
    let (left, right) = (parameter_types(first), parameter_types(second));
    if left.len() != right.len() || left.is_empty() {
        return false;
    }
    let differing: Vec<_> = left
        .iter()
        .zip(&right)
        .filter(|(a, b)| type_text(a) != type_text(b))
        .collect();
    let [(a, b)] = differing.as_slice() else { return false };
    let same_type = types.type_of(&a.span).zip(types.type_of(&b.span)).is_some_and(|(x, y)| x.name == y.name);
    !same_type && arity(a, types).zip(arity(b, types)).is_some_and(|(x, y)| x == y)
}
