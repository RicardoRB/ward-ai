//! Nonlocal names, special methods, repeated keywords, class patterns, shadowed imports and
//! parameter counts.
use crate::domain::syntax::{ASSIGNMENT_PARTS, BRACKETED_PARTS};
use super::bodies::{assigned_names, parameter_names};
use super::helpers::{MethodSignature, module_definitions, of_kinds};
use super::shapes::elements;
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

// ---- nonlocal ----

static NAMES: Pattern = Pattern::new(|| java_pattern("(?s)^(?:nonlocal|global)(.*)$"));

fn declared_names(statement: &str) -> Vec<String> {
    NAMES.captures(statement).map_or_else(Vec::new, |found| {
        found
            .text(1)
            .split(',')
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
            .map(str::to_owned)
            .collect()
    })
}

fn binds(scope: &str, name: &str) -> bool {
    let quoted = name;
    [
        format!("(?<![\\w.]){quoted}=(?!=)"),
        format!("def{quoted}\\("),
        format!("[(,]{quoted}[,:)=]"),
        format!("for{quoted}in"),
    ]
    .iter()
    .any(|pattern| java_pattern(pattern).is_match(scope))
}

fn is_function(node: &SyntaxNode) -> bool {
    node.kind == "funcdef" || node.kind == "async_funcdef"
}

fn nonlocal_unbound(ancestors: &[&SyntaxNode], names: &[String]) -> bool {
    let Some(inner) = ancestors.iter().rposition(|a| is_function(a)) else {
        return true;
    };
    let Some(outer) = ancestors[..inner].iter().rfind(|a| is_function(a)) else {
        return true;
    };
    let scope = text(outer);
    names.iter().any(|name| !binds(&scope, name))
}

/// A `nonlocal` or `global` name that no enclosing function binds.
#[must_use]
pub fn nonlocal(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["nonlocal_stmt"])
        .into_iter()
        .filter(|visit| {
            let names = declared_names(&text(visit.node));
            !names.is_empty() && nonlocal_unbound(&visit.ancestors, &names)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- special-method-signature ----

const WITH_VALUE: usize = 3;
const WITH_EXCEPTION: usize = 4;

static SPECIAL_ARGUMENTS: LazyLock<BTreeMap<String, usize>> = LazyLock::new(|| {
    let groups: [(usize, &[&str]); 4] = [
        (
            1,
            &[
                "len",
                "bool",
                "hash",
                "str",
                "repr",
                "iter",
                "next",
                "index",
                "bytes",
                "enter",
                "aiter",
                "anext",
                "await",
                "reversed",
                "length_hint",
                "fspath",
            ],
        ),
        (
            2,
            &[
                "getitem",
                "delitem",
                "contains",
                "eq",
                "ne",
                "lt",
                "le",
                "gt",
                "ge",
                "getattr",
                "getattribute",
                "delattr",
                "format",
                "delete",
                "instancecheck",
                "subclasscheck",
                "class_getitem",
            ],
        ),
        (
            WITH_VALUE,
            &["setitem", "setattr", "set", "get", "set_name"],
        ),
        (WITH_EXCEPTION, &["exit", "aexit"]),
    ];
    groups
        .iter()
        .flat_map(|(count, names)| names.iter().map(move |n| (format!("__{n}__"), *count)))
        .collect()
});

fn accepts(signature: &MethodSignature, expected: usize) -> bool {
    let required = signature
        .positional
        .iter()
        .filter(|p| !p.has_default)
        .count();
    let keyword_required = signature.keyword_only.iter().any(|p| !p.has_default);
    !keyword_required
        && required <= expected
        && (signature.varargs || expected <= signature.positional.len())
}

fn in_class(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rfind(|a| matches!(a.kind.as_str(), "funcdef" | "classdef" | "lambdef"))
        .is_some_and(|a| a.kind == "classdef")
}

/// A special method that takes the wrong number of parameters; `{method}` is its name.
#[must_use]
pub fn special_method_signature(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let name = super::helpers::defined_name(visit.node)?;
            let expected = *SPECIAL_ARGUMENTS.get(&name)?;
            let signature = MethodSignature::of(visit.node)?;
            (in_class(&visit.ancestors) && !accepts(&signature, expected))
                .then(|| Hit::with(visit.node.span, name))
        })
        .collect()
}

// ---- repeated-keyword ----

fn dictionary_keys(expression: &SyntaxNode) -> Vec<String> {
    let Some(first) = visits(expression, &|k| k == "atom").into_iter().next() else {
        return Vec::new();
    };
    let parts = &first.node.children;
    if parts.len() == BRACKETED_PARTS && text(&parts[0]) == "{" && parts[1].kind == "dictorsetmaker" {
        read_keys(&parts[1].children)
    } else {
        Vec::new()
    }
}

fn read_keys(items: &[SyntaxNode]) -> Vec<String> {
    let mut keys = Vec::new();
    for at in 0..items.len().saturating_sub(1) {
        let key = text(&items[at]);
        let quoted = key.len() >= 2
            && ((key.starts_with('"') && key.ends_with('"'))
                || (key.starts_with('\'') && key.ends_with('\'')));
        if text(&items[at + 1]) == ":" && key != "," && quoted {
            keys.push(key[1..key.len() - 1].to_owned());
        }
    }
    keys
}

fn collect_argument(argument: &SyntaxNode, keywords: &mut Vec<String>, keys: &mut Vec<String>) {
    let parts = &argument.children;
    if parts.len() == ASSIGNMENT_PARTS && text(&parts[1]) == "=" {
        keywords.push(text(&parts[0]));
    } else if parts.len() == 2 && text(&parts[0]) == "**" {
        keys.extend(dictionary_keys(&parts[1]));
    }
}

fn repeats(call: &SyntaxNode) -> bool {
    let parts = &call.children;
    if parts.len() != 2 || parts[1].kind != "trailer" {
        return false;
    }
    let (mut keywords, mut keys) = (Vec::new(), Vec::new());
    for list in parts[1].children.iter().filter(|c| c.kind == "arglist") {
        for argument in &list.children {
            collect_argument(argument, &mut keywords, &mut keys);
        }
    }
    keywords.iter().any(|k| keys.contains(k))
}

/// A call that passes a keyword both by name and through a `**` dictionary display.
#[must_use]
pub fn repeated_keyword(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| repeats(v.node))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- pattern-count ----

const BUILTIN_PATTERNS: &[&str] = &[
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

static CLASS_PATTERN: Pattern = Pattern::new(|| java_pattern("^([A-Za-z_]\\w*)\\((.*)\\)$"));
static MATCH_ARGS: Pattern = Pattern::new(|| java_pattern("^__match_args__=[\\(\\[](.*)[\\)\\]]$"));
static KEYWORD_ITEM: Pattern = Pattern::new(|| java_pattern("^\\w+=.*"));

fn allowed_positional(name: &str, root: &SyntaxNode) -> Option<usize> {
    let definitions = module_definitions(root);
    if BUILTIN_PATTERNS.contains(&name) && !definitions.contains_key(name) {
        return Some(1);
    }
    let definition = definitions.get(name).filter(|d| d.kind == "classdef")?;
    of_kinds(definition, &["expr_stmt"])
        .into_iter()
        .find_map(|v| {
            let source = text(v.node);
            MATCH_ARGS
                .captures(source.trim())
                .map(|args| elements(args.text(1)).len())
        })
}

/// A class pattern with more positional sub-patterns than the class accepts.
#[must_use]
pub fn pattern_count(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["class_pattern"])
        .into_iter()
        .filter(|visit| {
            let source = text(visit.node);
            CLASS_PATTERN
                .captures(source.trim())
                .is_some_and(|pattern| {
                    let positional = elements(pattern.text(2))
                        .iter()
                        .filter(|item| !KEYWORD_ITEM.is_whole_match(item))
                        .count();
                    allowed_positional(pattern.text(1), root).is_some_and(|max| positional > max)
                })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- shadowed-import ----

const IMPORT_WRAPPERS: &[&str] = &[
    "file_input",
    "stmt",
    "simple_stmts",
    "simple_stmt",
    "small_stmt",
    "import_stmt",
];

/// The `(first, alias)` of each name an import statement binds.
fn import_items(words: &[String]) -> Vec<(String, Option<String>)> {
    let mut items = Vec::new();
    let mut at = words
        .iter()
        .position(|w| w == "import")
        .map_or(words.len(), |i| i + 1);
    while at < words.len() {
        let first = words[at].clone();
        let mut alias = None;
        while at < words.len() && words[at] != "," {
            if words[at] == "as" && at + 1 < words.len() {
                alias = Some(words[at + 1].clone());
                at += 1;
            }
            at += 1;
        }
        items.push((first, alias));
        at += 1;
    }
    items
}

/// An import whose alias is already bound by an earlier import.
#[must_use]
pub fn shadowed_import(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut bound = BTreeSet::new();
    let mut found = Vec::new();
    for visit in of_kinds(root, &["import_name", "import_from"]) {
        if !visit
            .ancestors
            .iter()
            .all(|a| IMPORT_WRAPPERS.contains(&a.kind.as_str()))
        {
            continue;
        }
        let words: Vec<String> = leaves(visit.node).into_iter().map(text).collect();
        for (first, alias) in import_items(&words) {
            if alias.as_ref().is_some_and(|a| bound.contains(a)) {
                found.push(Hit::at(visit.node.span));
            }
            bound.insert(alias.unwrap_or(first));
        }
    }
    found
}

// ---- too-many-locals and positional-parameter-count ----

/// A function with more local names than `max`; `{value}` is the count.
pub fn too_many_locals(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter_map(|visit| {
                let mut locals = parameter_names(visit.node);
                locals.extend(assigned_names(visit.node));
                (locals.len() > max).then(|| Hit::with(visit.node.span, locals.len().to_string()))
            })
            .collect()
    })
}

static RECEIVER: Pattern = Pattern::new(|| java_pattern("(?:self|cls)(?::.*)?"));

fn typed_arguments(function: &SyntaxNode) -> &[SyntaxNode] {
    function
        .children
        .iter()
        .find(|c| c.kind == "parameters")
        .and_then(|p| p.children.iter().find(|c| c.kind == "typedargslist"))
        .map_or(&[], |list| list.children.as_slice())
}

fn positional_count(function: &SyntaxNode) -> usize {
    let mut count = 0;
    let mut first = true;
    for parameter in typed_arguments(function) {
        let marker =
            parameter.children.is_empty() && matches!(text(parameter).as_str(), "*" | "**");
        if marker {
            break;
        }
        if parameter.kind == "tfpdef" {
            let receiver = first && RECEIVER.is_whole_match(&text(parameter));
            count += usize::from(!receiver);
            first = false;
        }
    }
    count
}

/// A function with more positional parameters than `max`; `{value}` is the count.
pub fn positional_parameter_count(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        of_kinds(root, &["funcdef"])
            .into_iter()
            .filter_map(|visit| {
                let count = positional_count(visit.node);
                (count > max).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    })
}
