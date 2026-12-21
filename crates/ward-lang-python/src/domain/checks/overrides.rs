//! Overriding methods whose parameters differ from the overridden ones.
use super::class_model::{ClassModel, Method, Status};
use super::dunders::CORE;
use super::helpers::MethodSignature;
use super::support::{Hit, Pattern, java_pattern};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Renamed,
    Variadics,
}

static IGNORED_NAME: Pattern = Pattern::new(|| {
    java_pattern("^(?:_+$|(_[a-zA-Z0-9_]*[a-zA-Z0-9]+?$)|dummy|^ignored_|^unused_)")
});
static PRIVATE: Pattern = Pattern::new(|| java_pattern("^_{2,10}.*[^_]+_?$"));

const CONSTRUCTORS: [&str; 4] = ["__new__", "__init__", "__init_subclass__", "__post_init__"];

/// The special methods that older Python versions defined.
const LEGACY_METHODS: &[&str] = &["__cmp__", "__div__", "__nonzero__", "__unicode__"];

use super::helpers::Param;

fn bound(signature: &MethodSignature, method: &Method<'_>) -> Vec<Param> {
    let positional = &signature.positional;
    if method.decorated_with("staticmethod") || positional.is_empty() {
        return positional.clone();
    }
    positional[1..].to_vec()
}

fn keep_named(params: &[Param], kept: &[Param]) -> Vec<Param> {
    let names: HashSet<&str> = kept.iter().map(|param| param.name.as_str()).collect();
    params
        .iter()
        .filter(|param| names.contains(param.name.as_str()))
        .cloned()
        .collect()
}

fn ignored(first: &str, second: &str) -> bool {
    IGNORED_NAME.is_match(first) || IGNORED_NAME.is_match(second)
}

fn different_positional(original: &[Param], overriding: &[Param]) -> Vec<Kind> {
    let mut out = Vec::new();
    for index in 0..original.len().max(overriding.len()) {
        match (original.get(index), overriding.get(index)) {
            (_, None) => return vec![Kind::Number],
            (None, Some(second)) if !second.has_default => return vec![Kind::Number],
            (Some(first), Some(second))
                if !ignored(&first.name, &second.name) && first.name != second.name =>
            {
                out.push(Kind::Renamed);
            }
            _ => {}
        }
    }
    out
}

fn different_keywords(original: &[Param], overriding: &[Param]) -> Vec<Kind> {
    let originals: HashSet<&str> = original.iter().map(|param| param.name.as_str()).collect();
    let overridings: HashSet<&str> = overriding.iter().map(|param| param.name.as_str()).collect();
    let lost = !originals.is_subset(&overridings);
    let required_new = overriding
        .iter()
        .any(|param| !originals.contains(param.name.as_str()) && !param.has_default);
    if lost || required_new {
        vec![Kind::Number]
    } else {
        Vec::new()
    }
}

fn combine(positional: Vec<Kind>, keywords: Vec<Kind>) -> Vec<Kind> {
    if positional == [Kind::Number] && keywords == [Kind::Number] {
        return vec![Kind::Number];
    }
    positional.into_iter().chain(keywords).collect()
}

fn filtered(name: &str, kinds: Vec<Kind>) -> Vec<Kind> {
    if CONSTRUCTORS.contains(&name) {
        return Vec::new();
    }
    if CORE.contains(&name) || LEGACY_METHODS.contains(&name) {
        return kinds
            .into_iter()
            .filter(|kind| *kind == Kind::Number)
            .collect();
    }
    kinds
}

fn differences(
    parent: (&Method<'_>, &MethodSignature),
    child: (&Method<'_>, &MethodSignature, &str),
) -> Vec<Kind> {
    let (original, overriding) = (parent.1, child.1);
    let original_positional = bound(original, parent.0);
    let overriding_positional = bound(overriding, child.0);
    let original_keywords = if overriding.kwargs {
        keep_named(&original.keyword_only, &overriding.keyword_only)
    } else {
        original.keyword_only.clone()
    };
    let kept = if overriding.varargs {
        keep_named(&original_positional, &overriding_positional)
    } else {
        original_positional
    };
    let mut out = combine(
        different_positional(&kept, &overriding_positional),
        different_keywords(&original_keywords, &overriding.keyword_only),
    );
    if (original.kwargs && !overriding.kwargs) || (original.varargs && !overriding.varargs) {
        out.push(Kind::Variadics);
    }
    filtered(child.2, out)
}

fn skipped(name: &str, method: &Method<'_>) -> bool {
    name == "__init__"
        || PRIVATE.is_match(name)
        || method.decorated_with("setter")
        || method.decorated_with("overload")
}

fn reports(renamed: bool, kind: Kind) -> bool {
    (kind == Kind::Renamed) == renamed
}

fn overrides(root: &SyntaxNode, renamed: bool) -> Vec<Hit> {
    {
        let model = ClassModel::of(root);
        let mut found = Vec::new();
        for info in model.classes.values() {
            let order = model.order(&info.name);
            if order.status != Status::Known {
                continue;
            }
            for (name, method) in &info.methods {
                let parent = order
                    .names
                    .iter()
                    .skip(1)
                    .find_map(|ancestor| model.classes.get(ancestor)?.methods.get(name));
                let (Some(parent), Some(own)) = (parent, MethodSignature::of(method.node)) else {
                    continue;
                };
                let Some(inherited) = MethodSignature::of(parent.node) else {
                    continue;
                };
                if skipped(name, method) || parent.decorated_with("overload") {
                    continue;
                }
                found.extend(
                    differences((parent, &inherited), (method, &own, name))
                        .into_iter()
                        .filter(|kind| reports(renamed, *kind))
                        .map(|_| Hit::at(method.node.span)),
                );
            }
        }
        found
    }
}

/// An overriding method whose parameters differ in number or kind from the overridden ones.
pub fn override_signature_differs(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    overrides(root, false)
}

/// An overriding method whose parameters are renamed.
pub fn override_parameter_renamed(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    overrides(root, true)
}
