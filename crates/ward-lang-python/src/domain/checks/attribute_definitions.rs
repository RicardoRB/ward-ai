//! `attribute-defined-outside-init`: a `self.name` a method sets that nothing reached from the
//! initializers and set-up methods defines. A base class that the file does not declare may define
//! it, so a class is judged only when the file holds its whole hierarchy.
use super::bodies::own_scope;
use super::class_hierarchy::{Hierarchy, Lineage};
use super::helpers::{binding_targets, of_kinds, unwrap_any};
use super::name_table::{NameTable, attribute_of, self_attribute};
use super::setup_methods::{SETUP, SetupUses, first_parameter};
use super::support::{Hit, Pattern, java_pattern};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text, visits};

const SCOPES: [&str; 4] = ["funcdef", "async_funcdef", "lambdef", "classdef"];
const DEFINING: [&str; 8] =
    ["__init__", "__new__", "setUp", "asyncSetUp", "__post_init__", "setup_method", "setup_class", "setUpClass"];
/// The set-up methods that run on the class, so their first parameter, whatever its name, receives
/// what they set.
const CLASS_HOOKS: [&str; 2] = ["setup_class", "setUpClass"];
/// The methods with which a class, or a dataclass, builds its objects itself.
const INITIALIZERS: [&str; 2] = ["__init__", "__post_init__"];
static ACCESSOR: Pattern = Pattern::new(|| java_pattern("@\\w+\\.(setter|deleter)"));

fn in_scope(ancestors: &[&SyntaxNode], skip: usize) -> bool {
    ancestors.iter().skip(skip).any(|a| SCOPES.contains(&a.kind.as_str()))
}

pub(super) struct Method<'t> {
    name: String,
    pub(super) node: &'t SyntaxNode,
    /// An initializer, a property setter or a set-up method that always defines.
    pub(super) defining: bool,
    /// The text of the method, built once however many subclasses reach it.
    source: OnceCell<String>,
}

/// What one class of the file declares.
pub(super) struct ClassFacts<'t> {
    pub(super) methods: Vec<Method<'t>>,
    /// The names of the class body and of its `__slots__`.
    declared: BTreeSet<String>,
    /// A method such as `__setattr__` decides where a write goes, so nothing tells which
    /// attributes exist.
    pub(super) open: bool,
}

impl ClassFacts<'_> {
    pub(super) fn declares_initializer(&self) -> bool {
        INITIALIZERS.iter().any(|name| self.declared.contains(*name))
    }

    /// Whether the class has a `setup` method that no `__init__` of its own comes before.
    fn has_bare_setup(&self) -> bool {
        !self.declares_initializer() && self.methods.iter().any(|method| method.name == SETUP)
    }
}

fn definition_name(definition: &SyntaxNode) -> Option<String> {
    definition.children.iter().find(|c| c.kind == "name" || c.kind == "NAME").map(text)
}

/// The names that a target list binds as written, or the attribute names of a receiver.
fn target_names(target: &SyntaxNode, receiver: Option<&str>, found: &mut BTreeSet<String>) {
    let inner = unwrap_any(target);
    if let Some(name) = receiver.and_then(|receiver| attribute_of(inner, receiver)) {
        found.insert(name);
    } else if inner.kind == "NAME" {
        if receiver.is_none() {
            found.insert(text(inner));
        }
    } else if inner.kind != "atom_expr" {
        inner.children.iter().for_each(|child| target_names(child, receiver, found));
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
    let setters = property_setters(class);
    for method in &mut facts.methods {
        method.defining |= setters.contains(&method.name);
    }
    facts.open = facts.methods.iter().any(|m| m.name == "__setattr__");
    facts
}

/// The methods that `property(get, set)` or `property(fset=set)` makes setters.
fn property_setters(class: &SyntaxNode) -> BTreeSet<String> {
    own_scope(class, &["atom_expr"])
        .into_iter()
        .filter_map(|call| {
            let source = text(call);
            let arguments = source.strip_prefix("property(")?.strip_suffix(')')?.to_owned();
            let named = arguments.split(',').find_map(|one| one.strip_prefix("fset="));
            named.or_else(|| arguments.split(',').nth(1)).map(str::to_owned)
        })
        .collect()
}

fn add_member<'t>(facts: &mut ClassFacts<'t>, visit: &Visit<'t>) {
    let node = visit.node;
    match node.kind.as_str() {
        "expr_stmt" => {
            for target in targets_of(node, false) {
                target_names(target, None, &mut facts.declared);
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
fn sets_unnamed(method: &SyntaxNode, receiver: &str) -> bool {
    let call = format!("setattr({receiver},");
    let (dictionary, variables) = (format!("{receiver}.__dict__"), format!("vars({receiver})"));
    of_kinds(method, &["atom_expr"]).into_iter().any(|visit| {
        let source = text(visit.node);
        let by_call = source.strip_prefix(&call).is_some_and(|rest| !rest.starts_with(['"', '\'']));
        by_call || source.starts_with(&dictionary) || source.starts_with(&variables)
    })
}

/// The statements of a method body that can define attributes.
fn defining_statements(method: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(method, &|k| matches!(k, "expr_stmt" | "for_stmt" | "with_item"))
        .into_iter()
        .filter(|visit| !in_scope(&visit.ancestors, 1))
        .collect()
}

/// The names that a method defines on its receiver, by assignment or `setattr` with a literal name.
fn defined_by(method: &SyntaxNode, receiver: &str, found: &mut BTreeSet<String>) {
    for visit in defining_statements(method) {
        for target in targets_of(visit.node, true) {
            target_names(target, Some(receiver), found);
        }
    }
    let call = format!("setattr({receiver},");
    for visit in of_kinds(method, &["atom_expr"]) {
        if text(visit.node).starts_with(&call) {
            found.extend(literal_names(visit.node).into_iter().take(1));
        }
    }
}

/// A method that runs when an object or its class is set up, with the name under which it receives
/// what it sets.
struct Reached<'a, 't> {
    method: &'a Method<'t>,
    receiver: String,
}

impl<'a, 't> Reached<'a, 't> {
    fn root(method: &'a Method<'t>) -> Self {
        let class_hook = CLASS_HOOKS.contains(&method.name.as_str());
        let receiver = class_hook.then(|| first_parameter(method.node)).flatten();
        Self { method, receiver: receiver.unwrap_or_else(|| "self".to_owned()) }
    }

    /// A method that this one calls: one called on the class receives it under its own first name.
    fn callee(&self, method: &'a Method<'t>) -> Self {
        let own = (self.receiver != "self").then(|| first_parameter(method.node)).flatten();
        Self { method, receiver: own.unwrap_or_else(|| "self".to_owned()) }
    }

    fn is(&self, method: &Method<'t>) -> bool {
        std::ptr::eq(self.method, method)
    }
}

/// The methods of the lineage that run at set-up: the defining ones, `setup` when it defines for the
/// class, and the methods that one of those calls on its receiver.
fn reached<'a, 't>(lineage: &[&'a ClassFacts<'t>], with_setup: bool) -> Vec<Reached<'a, 't>> {
    let methods: Vec<&Method<'t>> = lineage.iter().flat_map(|class| &class.methods).collect();
    let is_root = |method: &&Method<'t>| method.defining || (with_setup && method.name == SETUP);
    let mut found: Vec<Reached<'a, 't>> = methods.iter().copied().filter(is_root).map(Reached::root).collect();
    let mut next = 0;
    while next < found.len() {
        let caller = found[next].method.source.get_or_init(|| text(found[next].method.node));
        for method in &methods {
            let callee = found[next].callee(method);
            let called = caller.contains(&format!("{}.{}(", found[next].receiver, method.name));
            if called && !found.iter().any(|f| f.is(method) && f.receiver == callee.receiver) {
                found.push(callee);
            }
        }
        next += 1;
    }
    found
}

/// Whether the always-defining methods of the classes, or the methods they call, hold `method`.
pub(super) fn set_up_reaches(classes: &[&ClassFacts<'_>], method: &SyntaxNode) -> bool {
    reached(classes, false).iter().any(|r| std::ptr::eq(r.method.node, method))
}

/// Whether `setup` defines attributes for the class that the lineage is of.
fn setup_defines(lineage: &Lineage<'_, '_>, uses: Option<&SetupUses<'_>>) -> bool {
    uses.filter(|_| !lineage.initialized).is_some_and(|uses| !uses.used(lineage))
}

/// The assignments of one class that its lineage does not account for.
fn outside(class: &ClassFacts<'_>, lineage: &Lineage<'_, '_>, uses: Option<&SetupUses<'_>>) -> Vec<Hit> {
    let reached = reached(&lineage.classes, setup_defines(lineage, uses));
    if reached.iter().any(|r| sets_unnamed(r.method.node, &r.receiver)) {
        return Vec::new();
    }
    let mut known = lineage.builtin_attributes.clone();
    lineage.classes.iter().for_each(|c| known.extend(c.declared.iter().cloned()));
    reached.iter().for_each(|r| defined_by(r.method.node, &r.receiver, &mut known));
    class
        .methods
        .iter()
        .filter(|method| !reached.iter().any(|r| r.is(method)))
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

/// A `self.x = ...` outside the initializers and set-up methods, when `x` is defined nowhere they
/// reach, in the class or in a base. A class whose hierarchy the file does not hold in full is not
/// judged.
#[must_use]
pub fn attribute_outside_init(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let classes = of_kinds(root, &["classdef"]);
    let facts: Vec<ClassFacts<'_>> = classes.iter().map(|visit| class_facts(visit.node)).collect();
    if !facts.iter().any(sets_outside) {
        return Vec::new();
    }
    let table = NameTable::of(root);
    let hierarchy = Hierarchy::new(&table, &classes, &facts);
    let uses = facts.iter().any(ClassFacts::has_bare_setup).then(|| SetupUses::of(root, &hierarchy));
    facts
        .iter()
        .enumerate()
        .filter_map(|(index, class)| Some(outside(class, &hierarchy.lineage(index)?, uses.as_ref())))
        .flatten()
        .collect()
}
