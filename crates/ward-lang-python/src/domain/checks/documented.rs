//! Checks whose exception is decided name by name or default by default: an overriding method
//! keeps the name of the base, an immutable default is safe to share, an enum member outlives
//! its cache.
use super::bodies::own_scope;
use super::django_settings::shapes;
use super::helpers::{decorator_names, decorator_names_near, of_kinds, unwrap_any};
use super::scope_names::FileNames;
use super::support::{FindBoxed, Hit};
use std::cell::OnceCell;
use std::sync::LazyLock;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, first_descendant, text};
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

const OVERRIDE: [&str; 2] = ["typing.override", "typing_extensions.override"];
const OVERLOAD: [&str; 2] = ["typing.overload", "typing_extensions.overload"];

/// Whether a decorator of the function with these ancestors is one of `wanted`, imported.
fn decorated_as<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], wanted: &[&str]) -> bool {
    decorator_names_near(ancestors)
        .iter()
        .any(|written| file.imported_as(ancestors, written).is_some_and(|meant| wanted.contains(&meant.as_str())))
}

/// Whether the function whose ancestors these are overrides a method of a base class.
pub(super) fn overrides<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode]) -> bool {
    decorated_as(file, ancestors, &OVERRIDE)
}

/// Whether the nearest function above a parameter is decorated with one of `wanted`.
fn owner_decorated<'t>(file: &FileNames<'t>, ancestors: &[&'t SyntaxNode], wanted: &[&str]) -> bool {
    ancestors
        .iter()
        .rposition(|node| node.kind == "funcdef")
        .is_some_and(|at| decorated_as(file, &ancestors[..at], wanted))
}

/// A function name outside `pattern`, unless an `@override` method takes it from its base.
pub fn function_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter(|function| !overrides(&file, &function.ancestors))
            .filter_map(|function| first_descendant(function.node, "NAME", &BTreeSet::new()))
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// A parameter name outside `pattern`, unless an `@override` method takes it from its base.
pub fn parameter_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["tfpdef"])
            .into_iter()
            .filter(|parameter| !owner_decorated(&file, &parameter.ancestors, &OVERRIDE))
            .filter_map(|parameter| {
                first_descendant(parameter.node, "NAME|'_'|'type'|'match'|'case'", &BTreeSet::new())
            })
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// The name of a class, function or parameter outside `pattern`, unless an `@override` method
/// takes it from its base.
pub fn declared_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        let file = FileNames::new(root);
        of_kinds(root, &["classdef", "funcdef", "tfpdef"])
            .into_iter()
            .filter(|declared| declared.node.kind != "funcdef" || !overrides(&file, &declared.ancestors))
            .filter_map(|declared| first_descendant(declared.node, "NAME", &BTreeSet::new()))
            .filter_map(|name| misnamed(name, &pattern))
            .collect()
    })
}

/// A public function without a docstring; an `@override` method is documented where it is first
/// declared.
#[must_use]
pub fn missing_method_docstring(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| {
            let name = function.node.children.get(1).map(text).unwrap_or_default();
            !name.starts_with('_') && !DOCUMENTED.iter().any(|shape| shape.matches(function.node)) && !overrides(&file, &function.ancestors)
        })
        .map(|function| Hit::at(function.node.span))
        .collect()
}

/// The functions whose body starts with a string.
static DOCUMENTED: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(funcdef .. (block NEWLINE INDENT (simple_stmts (expr_stmt STRING) ..) ..))",
        "(funcdef .. (block (simple_stmts (expr_stmt STRING) ..)))",
    ])
});

fn misnamed(name: &SyntaxNode, pattern: &JavaRegex) -> Option<Hit> {
    let written = text(name);
    (!pattern.is_whole_match(&written)).then(|| Hit::with(name.span, written))
}

/// A parameter named like one of `builtins`; the signature of an `@override` or `@overload`
/// function is not its own.
#[must_use]
pub(super) fn builtin_parameters(root: &SyntaxNode, builtins: &[&str]) -> Vec<Hit> {
    let file = FileNames::new(root);
    let fixed: Vec<&str> = OVERRIDE.iter().chain(&OVERLOAD).copied().collect();
    of_kinds(root, &["tfpdef"])
        .into_iter()
        .filter(|parameter| parameter.ancestors.iter().any(|a| a.kind == "parameters"))
        .filter(|parameter| {
            parameter.node.children.first().is_some_and(|n| builtins.contains(&text(n).as_str()))
                && !owner_decorated(&file, &parameter.ancestors, &fixed)
        })
        .map(|parameter| Hit::at(parameter.node.span))
        .collect()
}

/// What the file says about the values a default can safely share.
struct Shared<'t> {
    file: FileNames<'t>,
    /// The classes of the file that are frozen dataclasses.
    frozen: OnceCell<Vec<&'t SyntaxNode>>,
}

impl<'t> Shared<'t> {
    fn new(root: &'t SyntaxNode) -> Self {
        Self { file: FileNames::new(root), frozen: OnceCell::new() }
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
            return self.file.lookup(ancestors, head).is_none();
        }
        let Some(name) = self.file.imported_as(ancestors, head) else { return false };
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
        let Some((_, names)) = self.file.lookup(ancestors, name) else { return false };
        let [class] = names.classes.as_slice() else { return false };
        let frozen = self.frozen.get_or_init(|| frozen_classes(&self.file));
        !names.bound.binds() && frozen.iter().any(|one| std::ptr::eq(*one, *class))
    }

    /// `name = NewType("name", base)` as the only binding of the name, over an immutable base.
    fn new_type(&self, name: &str, ancestors: &[&'t SyntaxNode]) -> bool {
        let Some((scope, _)) = self.file.lookup(ancestors, name) else { return false };
        let [statement] = self.file.sites(scope, name)[..] else { return false };
        let written: String = text(statement).split_whitespace().collect();
        let Some((_, value)) = written.split_once('=') else { return false };
        let Some((callee, arguments)) = value.split_once('(') else { return false };
        let resolved = self.file.imported_as(ancestors, callee);
        matches!(resolved.as_deref(), Some("typing.NewType" | "typing_extensions.NewType"))
            && arguments
                .strip_suffix(')')
                .and_then(|a| a.split(',').nth(1))
                .is_some_and(|base| self.immutable_member(base, ancestors))
    }
}

fn frozen_classes<'t>(file: &FileNames<'t>) -> Vec<&'t SyntaxNode> {
    of_kinds(file.root, &["decorated"])
        .into_iter()
        .filter(|decorated| {
            decorator_names(decorated.node).iter().any(|written| {
                file.imported_as(&decorated.ancestors, written).as_deref() == Some("dataclasses.dataclass")
            }) && decorated.node.children.first().is_some_and(|decorators| {
                text(decorators).split_whitespace().collect::<String>().contains("frozen=True")
            })
        })
        .flat_map(|decorated| decorated.node.children.iter().filter(|c| c.kind == "classdef"))
        .collect()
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
pub fn call_in_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root);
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
pub fn call_in_dataclass_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let shared = Shared::new(root);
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
