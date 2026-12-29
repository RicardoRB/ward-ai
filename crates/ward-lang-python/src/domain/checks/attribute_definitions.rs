//! `attribute-defined-outside-init`: a `self.name` a method sets that nothing reached from the
//! initializers defines. A base class that the file does not declare may define it, so a class is
//! judged only when the file holds its whole hierarchy.
use super::class_hierarchy::{Hierarchy, Lineage};
use super::helpers::{binding_targets, of_kinds, unwrap_any};
use super::name_table::{NameTable, self_attribute};
use super::support::{Hit, Pattern, java_pattern};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text, visits};

const SCOPES: [&str; 4] = ["funcdef", "async_funcdef", "lambdef", "classdef"];
const DEFINING: [&str; 5] = ["__init__", "__new__", "setUp", "asyncSetUp", "__post_init__"];
static ACCESSOR: Pattern = Pattern::new(|| java_pattern("@\\w+\\.(setter|deleter)"));

fn in_scope(ancestors: &[&SyntaxNode], skip: usize) -> bool {
    ancestors.iter().skip(skip).any(|a| SCOPES.contains(&a.kind.as_str()))
}

struct Method<'t> {
    name: String,
    node: &'t SyntaxNode,
    /// An initializer or a property setter.
    defining: bool,
    /// The text of the method, built once however many subclasses reach it.
    source: OnceCell<String>,
}

/// What one class of the file declares.
pub(super) struct ClassFacts<'t> {
    methods: Vec<Method<'t>>,
    /// The names of the class body and of its `__slots__`.
    declared: BTreeSet<String>,
    /// A method such as `__setattr__` decides where a write goes, or an initializer sets names that
    /// the file does not spell, so nothing tells which attributes exist.
    pub(super) open: bool,
}

fn definition_name(definition: &SyntaxNode) -> Option<String> {
    definition.children.iter().find(|c| c.kind == "name" || c.kind == "NAME").map(text)
}

/// The names that a target list binds as written, or the `self.` names.
fn target_names(target: &SyntaxNode, own: bool, found: &mut BTreeSet<String>) {
    let inner = unwrap_any(target);
    if let Some(name) = self_attribute(inner).filter(|_| own) {
        found.insert(name);
    } else if inner.kind == "NAME" {
        if !own {
            found.insert(text(inner));
        }
    } else if inner.kind != "atom_expr" {
        inner.children.iter().for_each(|child| target_names(child, own, found));
    }
}

/// The targets of a statement, `with_value` leaving out a bare annotation, which defines nothing.
fn targets_of(statement: &SyntaxNode, with_value: bool) -> Vec<&SyntaxNode> {
    match statement.kind.as_str() {
        "for_stmt" => statement.children.get(1).into_iter().collect(),
        "with_item" => statement.children.get(2).into_iter().collect(),
        _ => {
            let declares = !with_value && statement.children.get(1).is_some_and(|c| c.kind == "annassign");
            let mut targets = binding_targets(statement);
            if declares && targets.is_empty() {
                targets.push(&statement.children[0]);
            }
            targets
        }
    }
}

/// The string names of a `__slots__` value, or of the second argument of `setattr`.
fn literal_names(node: &SyntaxNode) -> Vec<String> {
    of_kinds(node, &["STRING"])
        .into_iter()
        .map(|leaf| text(leaf.node).trim_matches(['"', '\'']).to_owned())
        .collect()
}

fn class_facts(class: &SyntaxNode) -> ClassFacts<'_> {
    let mut facts = ClassFacts { methods: Vec::new(), declared: BTreeSet::new(), open: false };
    for block in class.children.iter().filter(|c| c.kind == "block") {
        for visit in visits(block, &|k| matches!(k, "funcdef" | "classdef" | "expr_stmt")) {
            if !in_scope(&visit.ancestors, 0) {
                add_member(&mut facts, &visit);
            }
        }
    }
    facts.open |= facts.methods.iter().any(|m| m.name == "__setattr__" || (m.defining && sets_unnamed(m.node)));
    facts
}

fn add_member<'t>(facts: &mut ClassFacts<'t>, visit: &Visit<'t>) {
    let node = visit.node;
    match node.kind.as_str() {
        "expr_stmt" => {
            for target in targets_of(node, false) {
                target_names(target, false, &mut facts.declared);
                if text(target) == "__slots__" {
                    facts.declared.extend(literal_names(node));
                }
            }
        }
        kind => {
            let name = definition_name(node).unwrap_or_default();
            facts.declared.insert(name.clone());
            if kind == "funcdef" {
                let accessor = visit.parent().is_some_and(|p| p.kind == "decorated" && ACCESSOR.is_match(&text(p)));
                let defining = accessor || DEFINING.contains(&name.as_str());
                facts.methods.push(Method { name, node, defining, source: OnceCell::new() });
            }
        }
    }
}

/// Whether a method sets attributes by names that are not written out, as `setattr(self, key, v)`
/// and `self.__dict__.update(values)` do.
fn sets_unnamed(method: &SyntaxNode) -> bool {
    of_kinds(method, &["atom_expr"]).into_iter().any(|visit| {
        let source = text(visit.node);
        let by_call = source.starts_with("setattr(self,") && !source["setattr(self,".len()..].starts_with(['"', '\'']);
        by_call || source.starts_with("self.__dict__") || source.starts_with("vars(self)")
    })
}

/// The statements of a method body that can define attributes.
fn defining_statements(method: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(method, &|k| matches!(k, "expr_stmt" | "for_stmt" | "with_item"))
        .into_iter()
        .filter(|visit| !in_scope(&visit.ancestors, 1))
        .collect()
}

/// The `self.` names that a method defines, by assignment or `setattr` with a literal name.
fn defined_by(method: &SyntaxNode, found: &mut BTreeSet<String>) {
    for visit in defining_statements(method) {
        for target in targets_of(visit.node, true) {
            target_names(target, true, found);
        }
    }
    for visit in of_kinds(method, &["atom_expr"]) {
        if text(visit.node).starts_with("setattr(self,") {
            found.extend(literal_names(visit.node).into_iter().take(1));
        }
    }
}

/// The methods of the lineage that run when an object is built: the initializers, and the methods
/// that one of those calls on `self`.
fn reached<'a, 't>(lineage: &[&'a ClassFacts<'t>]) -> Vec<&'a Method<'t>> {
    let methods: Vec<&Method<'t>> = lineage.iter().flat_map(|class| &class.methods).collect();
    let mut found: Vec<&Method<'t>> = methods.iter().copied().filter(|m| m.defining).collect();
    let mut next = 0;
    while next < found.len() {
        let caller = found[next].source.get_or_init(|| text(found[next].node));
        for method in &methods {
            let called = caller.contains(&format!("self.{}(", method.name));
            if called && !found.iter().any(|f| std::ptr::eq(*f, *method)) {
                found.push(method);
            }
        }
        next += 1;
    }
    found
}

/// The assignments of one class that its lineage does not account for.
fn outside(class: &ClassFacts<'_>, lineage: &Lineage<'_, '_>) -> Vec<Hit> {
    let reached = reached(&lineage.classes);
    let mut known = lineage.builtin_attributes.clone();
    lineage.classes.iter().for_each(|c| known.extend(c.declared.iter().cloned()));
    reached.iter().for_each(|m| defined_by(m.node, &mut known));
    class
        .methods
        .iter()
        .filter(|method| !reached.iter().any(|r| std::ptr::eq(*r, *method)))
        .flat_map(|method| self_assignments(method.node))
        .filter(|(_, name)| !known.contains(name))
        .map(|(statement, name)| Hit::with(statement.span, name))
        .collect()
}

/// The assignments of a method whose first target is a `self.` name, with that name.
fn self_assignments(method: &SyntaxNode) -> impl Iterator<Item = (&SyntaxNode, String)> {
    defining_statements(method).into_iter().filter(|visit| visit.node.kind == "expr_stmt").filter_map(|visit| {
        let target = targets_of(visit.node, true).first().copied()?;
        Some((visit.node, self_attribute(unwrap_any(target))?))
    })
}

/// Whether a method that is no initializer sets an attribute, without which nothing is reported.
fn sets_outside(class: &ClassFacts<'_>) -> bool {
    class.methods.iter().any(|method| !method.defining && self_assignments(method.node).next().is_some())
}

/// A `self.x = ...` outside the initializers, when `x` is defined nowhere they reach, in the class
/// or in a base. A class whose hierarchy the file does not hold in full is not judged.
#[must_use]
pub fn attribute_outside_init(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let classes = of_kinds(root, &["classdef"]);
    let facts: Vec<ClassFacts<'_>> = classes.iter().map(|visit| class_facts(visit.node)).collect();
    if !facts.iter().any(sets_outside) {
        return Vec::new();
    }
    let table = NameTable::of(root);
    let hierarchy = Hierarchy::new(&table, &classes, &facts);
    facts
        .iter()
        .enumerate()
        .filter_map(|(index, class)| Some(outside(class, &hierarchy.lineage(index)?)))
        .flatten()
        .collect()
}
