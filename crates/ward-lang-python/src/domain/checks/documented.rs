//! Checks whose exception is decided name by name or default by default: an overriding method
//! keeps the name of the base, an immutable default is safe to share, an enum member outlives
//! its cache.
use super::batch14::resolve;
use super::bodies::own_scope;
use super::helpers::{decorated_with, decorator_names, of_kinds, unwrap_any};
use super::scope_names::{lookup, sites};
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use crate::domain::flow::{Aliases, import_aliases};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{first_descendant, text};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The parts of `parameter = value`.
const PARAMETER_WITH_DEFAULT: usize = 3;

/// The children of `: annotation = value`.
const ANNOTATED_WITH_VALUE: usize = 4;

/// Built-in types whose values cannot change.
const IMMUTABLE_BUILTINS: [&str; 9] =
    ["int", "float", "complex", "bool", "str", "bytes", "tuple", "frozenset", "range"];

/// Types of `typing` and `collections.abc` that are immutable or give a read-only view.
const IMMUTABLE_IMPORTS: [&str; 9] = [
    "Tuple", "FrozenSet", "Sequence", "Mapping", "AbstractSet", "Text", "ByteString", "LiteralString", "Literal",
];

/// Whether the function whose ancestors these are overrides a method of a base class.
fn overrides(ancestors: &[&SyntaxNode]) -> bool {
    decorated_with(ancestors, "override")
}

/// Whether the nearest function above a parameter carries one of `decorators`.
fn owner_decorated(ancestors: &[&SyntaxNode], decorators: &[&str]) -> bool {
    ancestors
        .iter()
        .rposition(|node| node.kind == "funcdef")
        .is_some_and(|at| decorators.iter().any(|name| decorated_with(&ancestors[..at], name)))
}

/// A function name outside `pattern`, unless an `@override` method takes it from its base.
pub fn function_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter(|function| !overrides(&function.ancestors))
            .filter_map(|function| first_descendant(function.node, "NAME", &BTreeSet::new()))
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// A parameter name outside `pattern`, unless an `@override` method takes it from its base.
pub fn parameter_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["tfpdef"])
            .into_iter()
            .filter(|parameter| !owner_decorated(&parameter.ancestors, &["override"]))
            .filter_map(|parameter| {
                first_descendant(parameter.node, "NAME|'_'|'type'|'match'|'case'", &BTreeSet::new())
            })
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

fn misnamed(name: &SyntaxNode, pattern: &JavaRegex) -> Option<Hit> {
    let written = text(name);
    (!pattern.is_whole_match(&written)).then(|| Hit::with(name.span, written))
}

/// A parameter named like one of `builtins`; the signature of an `@override` or `@overload`
/// function is not its own.
#[must_use]
pub(super) fn builtin_parameters(root: &SyntaxNode, builtins: &[&str]) -> Vec<Hit> {
    of_kinds(root, &["tfpdef"])
        .into_iter()
        .filter(|parameter| parameter.ancestors.iter().any(|a| a.kind == "parameters"))
        .filter(|parameter| {
            parameter.node.children.first().is_some_and(|n| builtins.contains(&text(n).as_str()))
                && !owner_decorated(&parameter.ancestors, &["override", "overload"])
        })
        .map(|parameter| Hit::at(parameter.node.span))
        .collect()
}

/// What the file says about the values a default can safely share.
struct Shared<'t> {
    root: &'t SyntaxNode,
    aliases: Aliases,
}

impl<'t> Shared<'t> {
    fn new(root: &'t SyntaxNode, unit: &SourceUnit) -> Self {
        Self { root, aliases: import_aliases(root, Some(unit.path())) }
    }

    /// Whether every value of the annotated type is immutable.
    fn immutable(&self, annotation: &SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
        let source = text(annotation);
        let source = source.trim_matches(['"', '\'']);
        source.split('|').all(|member| self.immutable_member(member.trim(), ancestors))
    }

    fn immutable_member(&self, member: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let (head, arguments) = member.split_once('[').map_or((member, ""), |(head, rest)| (head, rest));
        let head = head.trim();
        if head == "None" {
            return true;
        }
        if IMMUTABLE_BUILTINS.contains(&head) {
            return lookup(self.root, ancestors, head).is_none();
        }
        let path: Vec<String> = head.split('.').map(str::to_owned).collect();
        let Some(name) = resolve(&path, &self.aliases, &BTreeSet::new()) else { return false };
        let Some((module, last)) = name.rsplit_once('.') else { return false };
        if !matches!(module, "typing" | "collections.abc" | "typing_extensions") {
            return false;
        }
        match (last, arguments.strip_suffix(']')) {
            ("Optional", Some(inner)) => self.immutable_member(inner.trim(), ancestors),
            _ => IMMUTABLE_IMPORTS.contains(&last),
        }
    }

    /// Whether the call of `name` makes a frozen dataclass of the file, or a `NewType` of an
    /// immutable built-in type.
    fn immutable_instance(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        self.frozen_dataclass(name, ancestors) || self.new_type(name, ancestors)
    }

    fn frozen_dataclass(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let Some((_, names)) = lookup(self.root, ancestors, name) else { return false };
        let [class] = names.classes.as_slice() else { return false };
        of_kinds(self.root, &["decorated"]).iter().any(|decorated| {
            decorated.node.children.iter().any(|child| std::ptr::eq(child, *class))
                && decorated.node.children.first().is_some_and(|decorators| {
                    let written: String = text(decorators).split_whitespace().collect();
                    written.contains("dataclass(") && written.contains("frozen=True")
                })
        })
    }

    /// `name = NewType("name", base)` as the only binding of the name, over an immutable base.
    fn new_type(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let Some((scope, _)) = lookup(self.root, ancestors, name) else { return false };
        let [statement] = sites(scope, name)[..] else { return false };
        let written: String = text(statement).split_whitespace().collect();
        let Some((_, value)) = written.split_once('=') else { return false };
        let Some((callee, arguments)) = value.split_once('(') else { return false };
        let path: Vec<String> = callee.split('.').map(str::to_owned).collect();
        let resolved = resolve(&path, &self.aliases, &BTreeSet::new());
        matches!(resolved.as_deref(), Some("typing.NewType" | "typing_extensions.NewType"))
            && arguments
                .strip_suffix(')')
                .and_then(|a| a.split(',').nth(1))
                .is_some_and(|base| self.immutable_member(base, ancestors))
    }
}

/// The plain name that the call `value` calls, when the callee is one name.
fn called_name(value: &SyntaxNode) -> Option<String> {
    let [head, trailer] = unwrap_any(value).children.as_slice() else { return None };
    text(trailer).starts_with('(').then(|| text(head))
}

/// Whether `value` is a call, or a call of a method, other than of `tuple` and `frozenset`.
fn is_default_call(value: &SyntaxNode) -> bool {
    let value = unwrap_any(value);
    value.kind == "atom_expr"
        && value.children.first().is_some_and(|head| !matches!(text(head).as_str(), "tuple" | "frozenset"))
        && value.children.iter().skip(1).find(|c| !text(c).starts_with('.')).is_some_and(|c| text(c).starts_with('('))
}

/// A parameter list with a default that is a call whose result the calls of the function share
/// and can change.
#[must_use]
pub fn call_in_default(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root, unit);
    of_kinds(root, &["parameters"])
        .into_iter()
        .filter(|parameters| {
            let Some(list) = parameters.node.children.iter().find(|c| c.kind == "typedargslist") else {
                return false;
            };
            list.children.windows(PARAMETER_WITH_DEFAULT).any(|part| {
                let [parameter, assign, value] = part else { return false };
                text(assign) == "="
                    && is_default_call(value)
                    && !parameter.children.get(2).is_some_and(|a| shared.immutable(a, &parameters.ancestors))
                    && !called_name(value).is_some_and(|n| shared.immutable_instance(&n, &parameters.ancestors))
            })
        })
        .map(|parameters| Hit::at(parameters.node.span))
        .collect()
}

/// Callees of a field default that give a value no instance can change.
const SHARED_CALLS: [&str; 11] =
    ["field", "tuple", "frozenset", "int", "float", "str", "bytes", "bool", "complex", "Decimal", "Fraction"];

/// A dataclass with a field whose default is a call that every instance shares.
#[must_use]
pub fn call_in_dataclass_default(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root, unit);
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter(|decorated| is_dataclass(decorated.node))
        .filter(|decorated| {
            fields(decorated.node).into_iter().any(|value| {
                is_shared_call(value)
                    && !called_name(value).is_some_and(|n| shared.new_type(&n, &decorated.ancestors))
            })
        })
        .map(|decorated| Hit::at(decorated.node.span))
        .collect()
}

fn is_dataclass(decorated: &SyntaxNode) -> bool {
    decorator_names(decorated)
        .iter()
        .any(|name| name == "dataclass" || name == "dataclasses.dataclass")
}

/// The values of the annotated assignments of the class body.
fn fields(decorated: &SyntaxNode) -> Vec<&SyntaxNode> {
    decorated
        .children
        .iter()
        .filter(|child| child.kind == "classdef")
        .flat_map(|class| class.children.iter().filter(|c| c.kind == "block"))
        .flat_map(|block| own_scope(block, &["annassign"]))
        .filter(|assign| assign.children.len() == ANNOTATED_WITH_VALUE)
        .filter_map(|assign| assign.children.last())
        .collect()
}

/// `name(...)` or `module.name(...)` of a callee outside [`SHARED_CALLS`] and `Path`.
fn is_shared_call(value: &SyntaxNode) -> bool {
    let value = unwrap_any(value);
    let [head, trailer] = value.children.as_slice() else { return false };
    let head = text(head);
    value.kind == "atom_expr"
        && text(trailer).starts_with('(')
        && !SHARED_CALLS.contains(&head.as_str())
        && !matches!(head.as_str(), "Path" | "PurePath")
}
