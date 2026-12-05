//! Abstract classes, class bases, calls whose result is unused and undefined globals.
use super::bodies::{assigned_names, child, own_scope};
use super::class_index::enclosing_class;
use super::class_model::{ClassModel, Status};
use super::helpers::{defined_name, module_definitions, of_kinds};
use super::support::{Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

// ---- abstract classes ----

static CALL: Pattern = Pattern::new(|| java_pattern("^(\\w+)\\("));

fn abstract_instantiations(root: &SyntaxNode) -> Vec<Hit> {
    let model = ClassModel::of(root);
    let abstract_class = |name: &str| {
        model.classes.contains_key(name)
            && model.order(name).status == Status::Known
            && model.is_abc(name)
            && !model.unimplemented(name).is_empty()
    };
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            CALL.captures(&text(visit.node)).is_some_and(|call| {
                abstract_class(call.text(1)) && call.text(1) != enclosing_class(&visit.ancestors)
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

fn unimplemented_methods(root: &SyntaxNode) -> Vec<Hit> {
    let model = ClassModel::of(root);
    let mut found = Vec::new();
    for class in model.classes.values() {
        if model.order(&class.name).status == Status::Known && !class.declares_abstract() {
            let count = model.unimplemented(&class.name).len();
            found.extend((0..count).map(|_| Hit::at(class.node.span)));
        }
    }
    found
}

/// A call that instantiates an abstract class with open abstract methods.
#[must_use]
pub fn abstract_class_instantiated(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    abstract_instantiations(root)
}

/// A concrete class that leaves an abstract method unimplemented, once per method.
#[must_use]
pub fn abstract_method_not_overridden(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    unimplemented_methods(root)
}

// ---- class bases ----

static LITERAL: Pattern = Pattern::new(|| {
    java_pattern("^(?:[-+]?\\d[\\w.]*|'[^']*'|\"[^\"]*\"|None|True|False|\\[.*\\]|\\{.*\\})$")
});
static BINDING: Pattern = Pattern::new(|| java_pattern("^(\\w+)=(.+)$"));

fn inconsistent_order(root: &SyntaxNode) -> Vec<Hit> {
    let model = ClassModel::of(root);
    model
        .classes
        .values()
        .filter(|class| model.order(&class.name).status == Status::Inconsistent)
        .map(|class| Hit::at(class.node.span))
        .collect()
}

fn literal_names(
    root: &SyntaxNode,
    definitions: &HashMap<String, &SyntaxNode>,
) -> BTreeSet<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for statement in own_scope(root, &["expr_stmt"]) {
        if let Some(binding) = BINDING.captures(&text(statement)) {
            *counts.entry(binding.text(1).to_owned()).or_default() += 1;
            values.insert(binding.text(1).to_owned(), binding.text(2).to_owned());
        }
    }
    counts
        .into_iter()
        .filter(|(name, count)| {
            *count == 1 && !definitions.contains_key(name) && LITERAL.is_whole_match(&values[name])
        })
        .map(|(name, _)| name)
        .collect()
}

fn non_class_bases(root: &SyntaxNode) -> Vec<Hit> {
    let model = ClassModel::of(root);
    let definitions = module_definitions(root);
    let literals = literal_names(root, &definitions);
    let is_function = |base: &str| definitions.get(base).is_some_and(|d| d.kind == "funcdef");
    let mut found = Vec::new();
    for class in model.classes.values() {
        for base in &class.raw_bases {
            if LITERAL.is_whole_match(base) || literals.contains(base) || is_function(base) {
                found.push(Hit::at(class.node.span));
            }
        }
    }
    found
}

/// A class whose bases admit no consistent method resolution order.
#[must_use]
pub fn inconsistent_mro(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    inconsistent_order(root)
}

/// A class with a base that is a literal or a function.
#[must_use]
pub fn inherit_non_class(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    non_class_bases(root)
}

// ---- assigned-call ----

static ASSIGNMENT: Pattern = Pattern::new(|| java_pattern("^([\\w.,\\[\\]]+)=(.+)$"));

#[derive(PartialEq, Eq)]
enum Outcome {
    NoReturn,
    NoneReturned,
}

fn ends_with_raise(function: &SyntaxNode) -> bool {
    let body = child(function, "block").unwrap_or(function);
    body.children
        .iter()
        .rfind(|c| !text(c).trim().is_empty())
        .is_some_and(|last| text(last).trim().starts_with("raise"))
}

fn outcome(function: &SyntaxNode) -> Option<Outcome> {
    if !own_scope(function, &["yield_expr", "yield_stmt"]).is_empty()
        || text(function).starts_with("async")
    {
        return None;
    }
    let returns = own_scope(function, &["return_stmt"]);
    if returns.is_empty() {
        return (!ends_with_raise(function)).then_some(Outcome::NoReturn);
    }
    let only_none = returns
        .iter()
        .all(|r| matches!(text(r).as_str(), "return" | "returnNone"));
    only_none.then_some(Outcome::NoneReturned)
}

fn assigned_calls(root: &SyntaxNode, wanted: &Outcome) -> Vec<Hit> {
    let definitions = module_definitions(root);
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            ASSIGNMENT
                .captures(&source)
                .and_then(|a| {
                    super::batch3::plain_call(a.text(2)).map(|(callee, _)| callee.to_owned())
                })
                .and_then(|callee| definitions.get(&callee).copied())
                .filter(|definition| definition.kind == "funcdef")
                .and_then(outcome)
                .is_some_and(|found| found == *wanted)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// An assignment of the result of a call to a function that returns nothing.
#[must_use]
pub fn assigned_call_no_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    assigned_calls(root, &Outcome::NoReturn)
}

/// An assignment of the result of a call to a function that returns only `None`.
#[must_use]
pub fn assigned_call_none(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    assigned_calls(root, &Outcome::NoneReturned)
}

// ---- global-undefined ----

fn module_defined(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names = assigned_names(root);
    names.extend(
        own_scope(root, &["funcdef", "classdef"])
            .into_iter()
            .filter_map(defined_name),
    );
    names
}

/// A `global` name that a function assigns but the module never defines or imports.
#[must_use]
pub fn global_undefined(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let defined = module_defined(root);
    let imports: Vec<String> = own_scope(root, &["import_name", "import_from"])
        .into_iter()
        .map(text)
        .collect();
    let mut found = Vec::new();
    for function in of_kinds(root, &["funcdef"]) {
        let assigned = assigned_names(function.node);
        for global in own_scope(function.node, &["global_stmt"]) {
            for name in global
                .children
                .iter()
                .filter(|c| c.kind == "name")
                .map(text)
            {
                let imported = imports.iter().any(|i| i.contains(&name));
                if assigned.contains(&name) && !defined.contains(&name) && !imported {
                    found.push(Hit::at(global.span));
                }
            }
        }
    }
    found
}
