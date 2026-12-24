//! Exception statements, `field` calls, match patterns, conditions on functions, pointless
//! strings and first arguments.
use super::helpers::{decorator_names_near, defined_name, exempt_decorator, of_kinds};
use crate::domain::summary::origins::Origins;
use super::shapes::{class_head, statements};
use super::support::{Hit, Pattern, java_pattern};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

// ---- exception-statement ----

const BUILTIN_EXCEPTIONS: &[&str] = &[
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "BaseException",
    "BlockingIOError",
    "BrokenPipeError",
    "BufferError",
    "ConnectionError",
    "EOFError",
    "EnvironmentError",
    "Exception",
    "FileExistsError",
    "FileNotFoundError",
    "FloatingPointError",
    "IOError",
    "ImportError",
    "IndexError",
    "InterruptedError",
    "IsADirectoryError",
    "KeyError",
    "KeyboardInterrupt",
    "LookupError",
    "MemoryError",
    "ModuleNotFoundError",
    "NameError",
    "NotADirectoryError",
    "NotImplementedError",
    "OSError",
    "OverflowError",
    "PermissionError",
    "ProcessLookupError",
    "RecursionError",
    "ReferenceError",
    "RuntimeError",
    "StopIteration",
    "SyntaxError",
    "SystemError",
    "TimeoutError",
    "TypeError",
    "UnboundLocalError",
    "UnicodeError",
    "ValueError",
    "ZeroDivisionError",
];

static CLASS_HEADER: Pattern = Pattern::new(|| java_pattern("^class(\\w+)\\(([^)]*)\\):"));
static CALL: Pattern = Pattern::new(|| java_pattern("^(\\w+)\\("));

fn learn_exception(class_text: &str, exceptions: &mut BTreeSet<String>) {
    let Some(header) = CLASS_HEADER.captures(class_text) else {
        return;
    };
    if header
        .text(2)
        .split(',')
        .any(|b| exceptions.contains(b.trim()))
    {
        exceptions.insert(header.text(1).to_owned());
    }
}

/// A statement that builds an exception and does nothing with it.
#[must_use]
pub fn exception_statement(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut exceptions: BTreeSet<String> =
        BUILTIN_EXCEPTIONS.iter().map(|n| (*n).to_owned()).collect();
    for visit in of_kinds(root, &["classdef"]) {
        learn_exception(&text(visit.node), &mut exceptions);
    }
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            CALL.captures(&text(v.node))
                .is_some_and(|c| exceptions.contains(c.text(1)))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- field-call ----

static FIELD: Pattern = Pattern::new(|| java_pattern("^(?:dataclasses\\.)?field\\("));
static MAKE_DATACLASS: Pattern = Pattern::new(|| java_pattern("^make_dataclass\\("));
static DATACLASS: Pattern = Pattern::new(|| java_pattern("@(?:dataclasses\\.)?dataclass"));
static FIELD_VALUE: Pattern =
    Pattern::new(|| java_pattern("^[A-Za-z_]\\w*:[^=]*=(?:dataclasses\\.)?field\\("));

fn field_is_valid(ancestors: &[&SyntaxNode]) -> bool {
    if ancestors
        .iter()
        .any(|n| n.kind == "atom_expr" && MAKE_DATACLASS.is_match(&text(n)))
    {
        return true;
    }
    ancestors
        .iter()
        .rposition(|n| n.kind == "classdef")
        .is_some_and(|at| dataclass_body(ancestors, at))
}

fn dataclass_body(ancestors: &[&SyntaxNode], class_index: usize) -> bool {
    let class_text = text(ancestors[class_index]);
    let header = if class_text.starts_with('@') {
        class_text
            .find("class")
            .map_or("", |end| &class_text[..end])
            .to_owned()
    } else {
        String::new()
    };
    let decorated = DATACLASS.is_match(&header)
        || (class_index > 0
            && ancestors[class_index - 1].kind == "decorated"
            && DATACLASS.is_match(&text(ancestors[class_index - 1])));
    decorated
        && ancestors[class_index + 1..]
            .iter()
            .any(|n| FIELD_VALUE.is_match(&text(n)))
}

/// A `field(...)` call outside a dataclass field assignment.
#[must_use]
pub fn field_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| FIELD.is_match(&text(v.node)) && !field_is_valid(&v.ancestors))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- match-positional ----

static CLASS_NAME: Pattern = Pattern::new(|| java_pattern("^(?:async\\s*)?class\\s*(\\w+)"));
static PATTERN_HEAD: Pattern = Pattern::new(|| java_pattern("^(\\w+)\\((?!\\w+=)(?!\\))"));
static MATCH_ARGS: Pattern = Pattern::new(|| java_pattern("__match_args__="));
const SELF_TYPES: &[&str] = &[
    "bool",
    "bytearray",
    "bytes",
    "dict",
    "float",
    "frozenset",
    "int",
    "list",
    "set",
    "str",
    "tuple",
];

fn known_match_classes(root: &SyntaxNode) -> BTreeSet<String> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter_map(|visit| {
            let source = text(visit.node);
            let name = CLASS_NAME.captures(&source)?.text(1).to_owned();
            let dataclass = visit
                .parent()
                .is_some_and(|p| p.kind == "decorated" && DATACLASS.is_match(&text(p)));
            (MATCH_ARGS.is_match(&source) || dataclass).then_some(name)
        })
        .collect()
}

/// A class pattern with positional sub-patterns for a class that defines no match arguments.
#[must_use]
pub fn match_positional(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let known = known_match_classes(root);
    of_kinds(root, &["class_pattern"])
        .into_iter()
        .filter(|v| {
            PATTERN_HEAD.captures(&text(v.node)).is_some_and(|head| {
                known.contains(head.text(1)) && !SELF_TYPES.contains(&head.text(1))
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- missing-parentheses ----

static CONDITION: Pattern =
    Pattern::new(|| java_pattern("^(?:if|elif|while|assert)(\\w+)(?=[:,]|$)"));
static LAMBDA: Pattern = Pattern::new(|| java_pattern("^(\\w+)=lambda"));

fn top_level(ancestors: &[&SyntaxNode]) -> bool {
    !ancestors
        .iter()
        .any(|n| matches!(n.kind.as_str(), "funcdef" | "classdef" | "lambdef"))
}

fn module_callables(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| top_level(&v.ancestors))
        .map(|v| defined_name(v.node).unwrap_or_default())
        .collect();
    for visit in of_kinds(root, &["expr_stmt"]) {
        if let Some(lambda) = LAMBDA
            .captures(&text(visit.node))
            .filter(|_| top_level(&visit.ancestors))
        {
            names.insert(lambda.text(1).to_owned());
        }
    }
    names
}

/// A condition that names a function instead of calling it.
#[must_use]
pub fn missing_parentheses(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let callables = module_callables(root);
    of_kinds(root, &["if_stmt", "while_stmt", "assert_stmt"])
        .into_iter()
        .filter(|v| {
            CONDITION
                .captures(&text(v.node))
                .is_some_and(|c| callables.contains(c.text(1)))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- pointless-string ----

static STRING: Pattern = Pattern::new(|| {
    java_pattern(
        "(?s)^(?:[rRbBuUfF]{0,2}(?:'''[\\s\\S]*?'''|\"\"\"[\\s\\S]*?\"\"\"|'[^'\\n]*'|\"[^\"\\n]*\"))+$",
    )
});
static ASSIGNMENT: Pattern =
    Pattern::new(|| java_pattern("(?s)^[\\w.\\[\\]]+(?::[^=]*)?=(?!=)[\\s\\S]*$"));

fn owner(ancestors: &[&SyntaxNode]) -> String {
    for node in ancestors.iter().rev() {
        match node.kind.as_str() {
            "classdef" => return "classdef".to_owned(),
            "funcdef" => return defined_name(node).unwrap_or_default(),
            _ => {}
        }
    }
    "module".to_owned()
}

fn pointless_in(block: &SyntaxNode, owner: &str) -> Vec<Hit> {
    let all = statements(block);
    let attribute_scope = matches!(owner, "module" | "classdef" | "__init__");
    (1..all.len())
        .filter(|&at| {
            let after_assignment = attribute_scope && ASSIGNMENT.is_whole_match(&text(all[at - 1]));
            STRING.is_whole_match(text(all[at]).trim()) && !after_assignment
        })
        .map(|at| Hit::at(all[at].span))
        .collect()
}

/// A string statement that is neither a docstring nor an attribute docstring.
#[must_use]
pub fn pointless_string(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found: Vec<Hit> = of_kinds(root, &["block"])
        .iter()
        .flat_map(|v| pointless_in(v.node, &owner(&v.ancestors)))
        .collect();
    found.extend(pointless_in(root, "module"));
    found
}

// ---- first-argument ----

static BASES: Pattern =
    Pattern::new(|| java_pattern("(?s)^(?:async\\s*)?class\\s*\\w+\\s*\\(([^)]*)\\)\\s*:"));
static METACLASS_BASE: Pattern = Pattern::new(|| java_pattern("^(type|\\w*Meta|\\w*Type)$"));
static FIRST_NAME: Pattern = Pattern::new(|| java_pattern("^\\**\\s*(\\w+)"));

fn is_metaclass(class_text: &str) -> bool {
    BASES.captures(class_text.trim()).is_some_and(|header| {
        header.text(1).split(',').any(|base| {
            let name = base.trim();
            !name.contains('=') && METACLASS_BASE.is_whole_match(name)
        })
    })
}

fn first_name(parameters: &str) -> Option<String> {
    let inside = parameters.trim();
    let inside = inside.strip_prefix('(').unwrap_or(inside);
    let inside = inside.strip_suffix(')').unwrap_or(inside).trim();
    FIRST_NAME
        .captures(inside)
        .map(|name| name.text(1).to_owned())
}

// SQLAlchemy reads a `declared_attr` method as a method of the class, so its first parameter is
// the class: https://docs.sqlalchemy.org/en/20/orm/mixins.html
const DECLARED_ATTR: [&str; 4] = [
    "sqlalchemy.orm.declared_attr",
    "sqlalchemy.orm.decl_api.declared_attr",
    "sqlalchemy.ext.declarative.declared_attr",
    "sqlalchemy.ext.declarative.api.declared_attr",
];
const DECLARED_ATTR_FORMS: [&str; 2] = ["directive", "cascading"];

/// Whether a decorator of the function with these ancestors is SQLAlchemy's `declared_attr`, or
/// its `directive` or `cascading` form, however the file imports it.
pub(super) fn declared_attr(ancestors: &[&SyntaxNode], origins: &Origins) -> bool {
    decorator_names_near(ancestors).iter().any(|written| {
        let resolved = origins.resolve(written);
        let base = resolved.rsplit_once('.').filter(|(_, form)| DECLARED_ATTR_FORMS.contains(form));
        DECLARED_ATTR.contains(&base.map_or(resolved.as_str(), |(base, _)| base))
    })
}

fn first_parameter(function: &SyntaxNode) -> Option<String> {
    function
        .children
        .iter()
        .find(|c| c.kind == "parameters")
        .and_then(|p| first_name(&text(p)))
}

fn wrong_first(function: &SyntaxNode) -> bool {
    let name = defined_name(function).unwrap_or_default();
    if name.is_empty()
        || matches!(
            name.as_str(),
            "__class_getitem__" | "__new__" | "__init_subclass__"
        )
    {
        return false;
    }
    first_parameter(function).is_some_and(|first| first != "self")
}

/// A `declared_attr` method whose first parameter is not `cls`.
fn wrong_declared_first(function: &SyntaxNode) -> bool {
    first_parameter(function).is_some_and(|first| first != "cls")
}

fn judged(ancestors: &[&SyntaxNode]) -> bool {
    let owner = ancestors.iter().rev().find(|a| {
        matches!(
            a.kind.as_str(),
            "funcdef" | "classdef" | "async_funcdef" | "lambdef"
        )
    });
    owner.is_some_and(|o| o.kind == "classdef" && !is_metaclass(&class_head(o)))
        && !exempt_decorator(ancestors)
}

/// A method whose first parameter is not `self`, or not `cls` for a `declared_attr` method.
#[must_use]
pub fn first_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let origins = Origins::of(root);
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| judged(&v.ancestors))
        .filter_map(|v| {
            let (wrong, expected) = if declared_attr(&v.ancestors, &origins) {
                (wrong_declared_first(v.node), "cls")
            } else {
                (wrong_first(v.node), "self")
            };
            wrong.then(|| Hit::with(v.node.span, expected))
        })
        .collect()
}
