//! `__slots__` rules and attributes defined outside the initializer.
use crate::domain::syntax::ASSIGNMENT_PARTS;
use super::helpers::of_kinds;
use super::support::{Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const SCOPES: [&str; 4] = ["funcdef", "async_funcdef", "lambdef", "classdef"];

static SELF_TARGET: Pattern = Pattern::new(|| java_pattern("^self\\.(\\w+)$"));
static WORD: Pattern = Pattern::new(|| java_pattern("\\w+"));
static STRING: Pattern = Pattern::new(|| java_pattern("(?s)^(?:[rRbBuU]?)(['\"])(.*)\\1$"));

fn in_scope(ancestors: &[&SyntaxNode], skip: usize) -> bool {
    ancestors
        .iter()
        .skip(skip)
        .any(|a| SCOPES.contains(&a.kind.as_str()))
}

fn unwrap_statement(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    visits(statement, &|k| k == "expr_stmt")
        .into_iter()
        .find(|v| !in_scope(&v.ancestors, 1))
        .map(|v| v.node)
}

fn slots_value(body: &SyntaxNode) -> Option<&SyntaxNode> {
    body.children.iter().find_map(|statement| {
        let simple = unwrap_statement(statement)?;
        let kids = &simple.children;
        (kids.len() == ASSIGNMENT_PARTS && text(&kids[0]) == "__slots__" && text(&kids[1]) == "=")
            .then(|| &kids[2])
    })
}

fn string_leaves<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.children.is_empty() {
        if STRING.is_whole_match(&text(node)) {
            found.push(node);
        }
        return;
    }
    node.children.iter().for_each(|c| string_leaves(c, found));
}

fn unquote(source: &str) -> String {
    STRING
        .captures(source)
        .map_or_else(|| source.to_owned(), |c| c.text(2).to_owned())
}

fn definition_name(definition: &SyntaxNode) -> Option<String> {
    definition
        .children
        .iter()
        .find(|c| c.kind == "name" || c.kind == "NAME")
        .map(text)
}

fn class_level_names(body: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for visit in visits(body, &|k| matches!(k, "expr_stmt" | "funcdef" | "classdef")) {
        if in_scope(&visit.ancestors, 0) {
            continue;
        }
        let node = visit.node;
        if node.kind == "expr_stmt" {
            if node.children.len() >= ASSIGNMENT_PARTS && text(&node.children[1]) == "=" {
                names.insert(text(&node.children[0]));
            }
        } else {
            names.extend(definition_name(node));
        }
    }
    names
}

fn has_bases(class: &SyntaxNode) -> bool {
    let source = text(class);
    let (open, colon) = (source.find('('), source.find(')'));
    matches!((open, colon, source.find(':')), (Some(o), Some(c), Some(k)) if o < k && c > o + 1)
}

struct Slots<'t> {
    body: &'t SyntaxNode,
    leaves: Vec<&'t SyntaxNode>,
    names: BTreeSet<String>,
}

fn slots_of(class: &SyntaxNode) -> Option<Slots<'_>> {
    let body = class.children.iter().find(|c| c.kind == "block")?;
    let value = slots_value(body)?;
    let mut leaves = Vec::new();
    string_leaves(value, &mut leaves);
    if leaves.is_empty() && !text(value).starts_with('(') {
        return None;
    }
    let names = leaves.iter().map(|l| unquote(&text(l))).collect();
    Some(Slots {
        body,
        leaves,
        names,
    })
}

fn each_class(
    root: &SyntaxNode,
    per_class: impl Fn(&SyntaxNode, &Slots<'_>) -> Vec<Hit>,
) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .flat_map(|visit| slots_of(visit.node).map_or_else(Vec::new, |s| per_class(visit.node, &s)))
        .collect()
}

/// A slot that is also a class-level name.
#[must_use]
pub fn slots_conflict(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    each_class(root, |_, slots| {
        let class_level = class_level_names(slots.body);
        slots
            .leaves
            .iter()
            .filter_map(|leaf| {
                let name = unquote(&text(leaf));
                class_level
                    .contains(&name)
                    .then(|| Hit::with(leaf.span, name))
            })
            .collect()
    })
}

/// An annotated class attribute that is not a slot.
#[must_use]
pub fn slots_declare(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    each_class(root, |class, slots| {
        if slots.names.contains("__dict__") || has_bases(class) {
            return Vec::new();
        }
        slots
            .body
            .children
            .iter()
            .filter(|c| c.kind == "stmt")
            .filter_map(|statement| {
                let simple = unwrap_statement(statement)?;
                let [target, annotation] = simple.children.as_slice() else {
                    return None;
                };
                let name = text(target);
                let note = text(annotation);
                // with a value the name is a class variable, which `class-variable-slots-conflict` covers
                let has_value = annotation.children.iter().any(|c| text(c) == "=");
                (note.starts_with(':')
                    && !has_value
                    && !note.contains("ClassVar")
                    && !slots.names.contains(&name)
                    && WORD.is_whole_match(&name))
                    .then(|| Hit::with(target.span, name))
            })
            .collect()
    })
}

/// A `self.x = ...` in a method where `x` is not a slot.
#[must_use]
pub fn slots_assign(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    each_class(root, |class, slots| {
        if slots.names.contains("__dict__") || has_bases(class) {
            return Vec::new();
        }
        visits(slots.body, &|k| k == "expr_stmt")
            .into_iter()
            .filter_map(|visit| {
                let scopes: Vec<&&SyntaxNode> = visit
                    .ancestors
                    .iter()
                    .filter(|a| SCOPES.contains(&a.kind.as_str()))
                    .collect();
                if scopes.len() != 1 || scopes[0].kind != "funcdef" {
                    return None;
                }
                let kids = &visit.node.children;
                if kids.len() < ASSIGNMENT_PARTS || text(&kids[1]) != "=" {
                    return None;
                }
                let target = SELF_TARGET.captures(&text(&kids[0]))?;
                let name = target.text(1).to_owned();
                (!slots.names.contains(&name)).then(|| Hit::with(visit.node.span, name))
            })
            .collect()
    })
}

// ---- attribute-outside-init ----

static ACCESSOR: Pattern = Pattern::new(|| java_pattern("@\\w+\\.(setter|deleter)"));
const DEFINING: [&str; 5] = [
    "__init__",
    "__new__",
    "setUp",
    "asyncSetUp",
    "__post_init__",
];

struct Assignment<'t> {
    attribute: String,
    node: &'t SyntaxNode,
    method: String,
    defining: bool,
}

/// The target of `target = value` or `target: type = value`; without `with_value`, also of
/// `target: type`, which only declares the name.
fn assigned_target(statement: &SyntaxNode, with_value: bool) -> Option<&SyntaxNode> {
    let kids = &statement.children;
    if kids.len() >= ASSIGNMENT_PARTS && text(&kids[1]) == "=" {
        return Some(&kids[0]);
    }
    let annotation = kids.get(1).filter(|c| kids.len() == 2 && c.kind == "annassign")?;
    (!with_value || annotation.children.iter().any(|c| text(c) == "=")).then_some(&kids[0])
}

fn assignment_of<'t>(
    statement: &'t SyntaxNode,
    method: &str,
    defining: bool,
) -> Option<Assignment<'t>> {
    let target = SELF_TARGET.captures(&text(assigned_target(statement, true)?))?;
    Some(Assignment {
        attribute: target.text(1).to_owned(),
        node: statement,
        method: method.to_owned(),
        defining,
    })
}

struct Layout<'t> {
    methods: Vec<(&'t SyntaxNode, bool)>,
    class_level: BTreeSet<String>,
}

fn layout(class: &SyntaxNode) -> Layout<'_> {
    let mut found = Layout {
        methods: Vec::new(),
        class_level: BTreeSet::new(),
    };
    for block in class.children.iter().filter(|c| c.kind == "block") {
        for visit in visits(block, &|k| {
            matches!(k, "funcdef" | "classdef" | "expr_stmt")
        }) {
            if in_scope(&visit.ancestors, 0) {
                continue;
            }
            let node = visit.node;
            match node.kind.as_str() {
                "funcdef" => {
                    let accessor = visit
                        .parent()
                        .is_some_and(|p| p.kind == "decorated" && ACCESSOR.is_match(&text(p)));
                    found.methods.push((node, accessor));
                    found.class_level.extend(definition_name(node));
                }
                "classdef" => found.class_level.extend(definition_name(node)),
                _ => {
                    if let Some(target) = assigned_target(node, false) {
                        found.class_level.insert(text(target));
                    }
                }
            }
        }
    }
    found
}

struct ClassFacts<'t> {
    name: String,
    bases: Vec<String>,
    names: BTreeSet<String>,
    defining_text: String,
    assignments: Vec<Assignment<'t>>,
}

fn class_facts(class: &SyntaxNode) -> ClassFacts<'_> {
    let found_layout = layout(class);
    let source = text(class);
    let mut facts = ClassFacts {
        name: super::shapes::class_name_of(&source),
        bases: super::class_index::bases_of(&source),
        names: found_layout.class_level,
        defining_text: String::new(),
        assignments: Vec::new(),
    };
    for (method, accessor) in &found_layout.methods {
        let name = definition_name(method).unwrap_or_default();
        let defining = DEFINING.contains(&name.as_str()) || *accessor;
        if defining {
            facts.defining_text.push_str(&text(method));
        }
        for visit in visits(method, &|k| k == "expr_stmt") {
            if in_scope(&visit.ancestors, 1) {
                continue;
            }
            if let Some(assignment) = assignment_of(visit.node, &name, defining) {
                if defining {
                    facts.names.insert(assignment.attribute.clone());
                }
                facts.assignments.push(assignment);
            }
        }
    }
    facts
}

/// Whether a base declared in this file, or one of its own bases, holds the name.
fn base_holds(
    classes: &[ClassFacts<'_>],
    bases: &[String],
    attribute: &str,
    seen: &mut BTreeSet<String>,
) -> bool {
    bases.iter().any(|base| {
        let base = base.split('[').next().unwrap_or(base);
        let base = base.rsplit('.').next().unwrap_or(base);
        classes.iter().find(|c| c.name == base).is_some_and(|parent| {
            seen.insert(base.to_owned())
                && (parent.names.contains(attribute)
                    || base_holds(classes, &parent.bases, attribute, seen))
        })
    })
}

/// A `self.x = ...` outside the initializers, when `x` is defined nowhere they reach, in the
/// class or in a base declared in the same file. A base from another file is not read, so the
/// rule has low certainty.
#[must_use]
pub fn attribute_outside_init(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let classes: Vec<ClassFacts<'_>> = of_kinds(root, &["classdef"])
        .into_iter()
        .map(|class| class_facts(class.node))
        .collect();
    classes
        .iter()
        .flat_map(|class| {
            class.assignments.iter().filter_map(|a| {
                let accounted = a.defining
                    || class.names.contains(&a.attribute)
                    || class.defining_text.contains(&format!("self.{}(", a.method))
                    || base_holds(&classes, &class.bases, &a.attribute, &mut BTreeSet::new());
                (!accounted).then(|| Hit::with(a.node.span, a.attribute.clone()))
            })
        })
        .collect()
}

// ---- redefined-slots-in-subclass ----

static CLASS_NAME: Pattern = Pattern::new(|| java_pattern("^class(\\w+)[:(]"));
static BASE: Pattern = Pattern::new(|| java_pattern("^class\\w+\\((\\w+)\\)"));
static SLOT: Pattern = Pattern::new(|| java_pattern("['\"]([^'\"]+)['\"]"));

fn own_slots(class: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for assignment in super::bodies::own(class, &["expr_stmt"], &super::bodies::SCOPES) {
        let source = text(assignment);
        if source.starts_with("__slots__=") {
            names.extend(
                SLOT.captures_all(&source)
                    .iter()
                    .map(|s| s.text(1).to_owned()),
            );
        }
    }
    names
}

/// A subclass that lists a slot its single base already lists.
#[must_use]
pub fn redefined_slots_in_subclass(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let classes = of_kinds(root, &["classdef"]);
    let mut slots: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for visit in &classes {
        if let Some(name) = CLASS_NAME.captures(&text(visit.node)) {
            slots
                .entry(name.text(1).to_owned())
                .or_insert_with(|| own_slots(visit.node));
        }
    }
    classes
        .iter()
        .filter(|visit| {
            BASE.captures(&text(visit.node))
                .and_then(|base| slots.get(base.text(1)))
                .is_some_and(|inherited| {
                    inherited
                        .intersection(&own_slots(visit.node))
                        .next()
                        .is_some()
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
