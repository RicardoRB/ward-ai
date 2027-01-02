//! Java checks on overload order, duplicated string constants and stored arrays.
use super::jnodes::{field_names, holder_modifiers, kid, kids, members_of};
use super::jsyntax::{assignment_target, assignment_value, assignments, class_members};
use super::members;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

fn skip(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| (*k).to_owned()).collect()
}

const METHODS: [&str; 4] = [
    "methodDeclaration",
    "genericMethodDeclaration",
    "interfaceMethodDeclaration",
    "genericInterfaceMethodDeclaration",
];

fn method_of_member<'a>(
    member: &'a SyntaxNode,
    not_entered: &BTreeSet<String>,
) -> Option<&'a SyntaxNode> {
    METHODS
        .iter()
        .find_map(|kind| first_descendant(member, kind, not_entered))
}

/// What the order of overloads must also respect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadOrder {
    /// Overloads stay together.
    Grouped,
    /// Overloads stay together and never follow a longer one.
    ByArity,
}

/// A method declared apart from its overloads, or (with `ByArity`) after a longer overload.
pub fn overload_methods_declaration_order(order: OverloadOrder) -> FindBoxed {
    Box::new(move |root, _| {
        let not_entered = skip(&["block", "classBody", "interfaceBody", "enumBodyDeclarations", "recordBody"]);
        let name_skipped = skip(&[
            "typeTypeOrVoid",
            "typeType",
            "typeParameters",
            "formalParameters",
            "annotation",
        ]);
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "classBody" || k == "interfaceBody") {
            let mut earlier: BTreeSet<String> = BTreeSet::new();
            let mut previous: Option<(String, usize)> = None;
            for member in &visit.node.children {
                let Some(method) = method_of_member(member, &not_entered) else {
                    continue;
                };
                let method_name = first_descendant(method, "identifier", &name_skipped)
                    .map(text)
                    .unwrap_or_default();
                let arity =
                    first_descendant(method, "formalParameters", &not_entered).map_or(0, |f| {
                        all_descendants(f)
                            .iter()
                            .filter(|n| n.kind == "formalParameter")
                            .count()
                    });
                let overload = previous.as_ref().is_some_and(|(p, _)| *p == method_name);
                let smaller = previous.as_ref().is_some_and(|(_, a)| arity < *a);
                if (!overload && earlier.contains(&method_name))
                    || (overload && order == OverloadOrder::ByArity && smaller)
                {
                    found.push(Hit::at(member.span));
                }
                earlier.insert(method_name.clone());
                previous = Some((method_name, arity));
            }
        }
        found
    })
}

fn constant_value(declarator: &SyntaxNode) -> Option<(String, String)> {
    let written = text(declarator);
    let equals = written.find('=')?;
    let value = &written[equals + 1..];
    let quoted = value.starts_with('"')
        && value.ends_with('"')
        && value.len() > 2
        && value[1..].find('"') == Some(value.len() - 2);
    quoted.then(|| (value.to_owned(), written[..equals].to_owned()))
}

/// A string literal repeated in a class that already holds it as a constant.
pub fn deduplicate_constants() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|class| {
                let mut constants: BTreeMap<String, String> = BTreeMap::new();
                let mut initializers: Vec<*const SyntaxNode> = Vec::new();
                for member in members_of(class.node)
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                {
                    let modifiers = holder_modifiers(member.holder);
                    let string_typed =
                        kid(member.node, "typeType").is_some_and(|t| text(t).ends_with("String"));
                    if !(modifiers.iter().any(|w| w == "static")
                        && modifiers.iter().any(|w| w == "final")
                        && string_typed)
                    {
                        continue;
                    }
                    for declarator in all_descendants(member.node)
                        .into_iter()
                        .filter(|n| n.kind == "variableDeclarator")
                    {
                        if let Some((value, constant)) = constant_value(declarator) {
                            constants.entry(value).or_insert(constant);
                            initializers.extend(
                                all_descendants(declarator)
                                    .into_iter()
                                    .filter(|n| n.kind == "expression")
                                    .map(std::ptr::from_ref),
                            );
                        }
                    }
                }
                visits(class.node, &|k| k == "expression")
                    .into_iter()
                    .filter(|v| {
                        constants.contains_key(&text(v.node))
                            && !initializers.contains(&std::ptr::from_ref(v.node))
                    })
                    .filter(|v| v.ancestors.iter().all(|a| a.kind != "annotation"))
                    .map(|v| Hit::with(v.node.span, constants[&text(v.node)].clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

fn marks_array(child: &SyntaxNode) -> bool {
    let written = text(child);
    written == "..."
        || (written.ends_with(']')
            && matches!(child.kind.as_str(), "typeType" | "variableDeclaratorId"))
}

fn array_parameters(callable: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(callable)
        .into_iter()
        .filter(|n| n.kind == "formalParameter" && n.children.iter().any(marks_array))
        .flat_map(|p| kids(p, "variableDeclaratorId"))
        .filter_map(|id| id.children.first().map(text))
        .collect()
}

/// An assignment that stores an array parameter in a field without copying it.
pub fn array_is_stored_directly() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "classBody") {
            let fields: BTreeSet<String> = class_members(visit.node)
                .into_iter()
                .filter_map(members::declaration)
                .filter(|d| d.kind == members::FIELD)
                .flat_map(field_names)
                .collect();
            for member in class_members(visit.node) {
                if holder_modifiers(member).iter().any(|w| w == "private") {
                    continue;
                }
                let callable = members::declaration(member)
                    .filter(|d| d.kind == members::METHOD || d.kind == members::CONSTRUCTOR);
                let Some(callable) = callable else {
                    continue;
                };
                let arrays = array_parameters(callable);
                for assignment in assignments(callable) {
                    let value = assignment_value(assignment);
                    let target = assignment_target(assignment);
                    let bare = target.strip_prefix("this.").unwrap_or(&target);
                    if arrays.contains(&value) && fields.contains(bare) {
                        found.push(Hit::with(assignment.span, value));
                    }
                }
            }
        }
        found
    })
}
