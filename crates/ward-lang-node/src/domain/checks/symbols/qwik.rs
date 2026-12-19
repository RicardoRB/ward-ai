//! The Qwik rules that Biome and Qwik's own lint document: `use*` hooks only where Qwik can run
//! them, route loaders and actions in the files that serve routes, and plain functions that Qwik
//! cannot serialize where a `$` closure or an `on*$` handler needs one. Each check reads only files
//! that import from `@builder.io/qwik` or `@builder.io/qwik-city`.

use crate::domain::checks::scoped::support::sort_by_start;
use super::tree::{Call, calls, declared_name, function_of, is_function, is_hook_name};
use crate::domain::project::imports::imported_names;
use crate::domain::project::occurrences::{Role, occurrences, other_counts};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, first_leaf, leaf_text, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const QWIK: &str = "@builder.io/qwik";
const QWIK_CITY: &str = "@builder.io/qwik-city";
const COMPONENT: &str = "component$";
const LOADERS: [&str; 2] = ["routeLoader$", "routeAction$"];
const ROUTE_FILES: [&str; 3] = ["index", "layout", "plugin"];

/// The names the file imports from a package of Qwik, by local name, with the member imported.
fn imports_from(root: &SyntaxNode, wanted: &dyn Fn(&str) -> bool) -> BTreeMap<String, String> {
    imported_names(root)
        .into_iter()
        .filter(|import| wanted(&import.specifier))
        .map(|import| (import.local, import.member))
        .collect()
}

fn is_qwik(specifier: &str) -> bool {
    specifier == QWIK || specifier == QWIK_CITY
}

/// Reports a call of a `use*` hook of Qwik outside a `component$` callback and outside another `use*`
/// function.
#[derive(Debug, Clone)]
pub struct HookUsageCheck {
    message: String,
}

impl HookUsageCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the call sits in a `component$` callback, a function named `use*`, or a variable named
/// `use*` that holds a function.
fn runs_where_hooks_may(call: &Call<'_>) -> bool {
    let mut in_function = false;
    for (index, ancestor) in call.ancestors.iter().enumerate().rev() {
        if is_function(ancestor) {
            in_function = true;
        }
        let named_hook = declared_name(ancestor).is_some_and(|name| is_hook_name(&name));
        let hook_function = ancestor.kind == "functionDeclaration" && named_hook;
        let hook_variable = ancestor.kind == "variableDeclaration" && named_hook && in_function;
        let component = in_function
            && ancestor.kind == "arguments"
            && index > 0
            && call.ancestors[index - 1].children.first().is_some_and(|callee| text(callee) == COMPONENT);
        if hook_function || hook_variable || component {
            return true;
        }
    }
    false
}

impl RuleCheck for HookUsageCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let imports = imports_from(root, &is_qwik);
        if imports.is_empty() {
            return Vec::new();
        }
        calls(root)
            .into_iter()
            .filter(|call| imports.get(&call.callee).is_some_and(|member| is_hook_name(member)))
            .filter(|call| !runs_where_hooks_may(call))
            .map(|call| RuleMatch::at(call.callee_span, self.message.clone()))
            .collect()
    }
}

/// Reports a route loader or action that is declared outside a route file, is not exported, or is not
/// named `use*`.
#[derive(Debug, Clone)]
pub struct LoaderLocationCheck {
    location: String,
    export: String,
    name: String,
}

impl LoaderLocationCheck {
    /// The check with the messages of a wrong location, a missing export and a wrong name.
    #[must_use]
    pub const fn new(location: String, export: String, name: String) -> Self {
        Self { location, export, name }
    }
}

/// Whether the file is `index`, `layout` or `plugin` (or a named variant such as `layout-admin` or
/// `plugin@auth`) under a `routes` folder.
fn is_route_file(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let file = parts.pop().unwrap_or("");
    let stem = file.split('.').next().unwrap_or(file);
    let base = stem.split(['@', '-']).next().unwrap_or(stem);
    parts.contains(&"routes") && ROUTE_FILES.contains(&base)
}

/// The variable a call initializes, and whether its statement is exported; none when the call is not
/// the initializer of a variable outside every function.
fn holder(call: &Call<'_>) -> Option<(String, bool)> {
    let at = call.ancestors.iter().rposition(|ancestor| ancestor.kind == "variableDeclaration")?;
    if call.ancestors[at..].iter().any(|ancestor| is_function(ancestor)) {
        return None;
    }
    let exported = call.ancestors[..at].iter().any(|ancestor| {
        ancestor.kind == "exportStatement" || ancestor.children.iter().any(|child| child.kind == "'export'")
    });
    Some((declared_name(call.ancestors[at])?, exported))
}

impl RuleCheck for LoaderLocationCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let imports = imports_from(root, &|specifier| specifier == QWIK_CITY);
        let mut found = Vec::new();
        for call in calls(root) {
            if !imports.get(&call.callee).is_some_and(|member| LOADERS.contains(&member.as_str())) {
                continue;
            }
            if !is_route_file(unit.path()) {
                found.push(RuleMatch::at(call.callee_span, self.location.clone()));
            }
            match holder(&call) {
                Some((name, true)) => {
                    if !name.starts_with("use") {
                        found.push(RuleMatch::at(call.callee_span, self.name.clone()));
                    }
                }
                _ => found.push(RuleMatch::at(call.callee_span, self.export.clone())),
            }
        }
        found
    }
}

/// Reports a plain function that Qwik cannot serialize inside a `$` closure or an `on*$` handler.
///
/// It reads a function bound by `const name = () => ...` inside a function and read
/// in the callback of a `use*$` call, and such a function (bound anywhere) passed as an `on*$` handler.
///
/// shortcut: reads functions bound by a plain `const` initializer; a function declaration, a mutated
/// `let` and a value that is not a function are not checked; upgrade with the type of each captured
/// value.
#[derive(Debug, Clone)]
pub struct SerializableScopeCheck {
    captured: String,
    handler: String,
}

impl SerializableScopeCheck {
    /// The check with the messages of a captured function and of a handler.
    #[must_use]
    pub const fn new(captured: String, handler: String) -> Self {
        Self { captured, handler }
    }
}

/// A function bound once by a `const` initializer that is an arrow or function expression.
struct PlainFunction {
    declaration: Span,
    nested: bool,
}

fn plain_functions(root: &SyntaxNode) -> BTreeMap<String, PlainFunction> {
    let mut found = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "variableDeclaration") {
        let node = visit.node;
        let initial = node.children.iter().position(|child| matches!(child.kind.as_str(), "'='")).and_then(|i| node.children.get(i + 1));
        let is_function_value = initial.is_some_and(|init| init.children.first().is_some_and(|first| first.kind == "anonymousFunction"));
        if let Some(name) = declared_name(node).filter(|_| is_function_value)
            && let Some(leaf) = first_leaf(node)
        {
            let nested = visit.ancestors.iter().any(|ancestor| is_function(ancestor));
            found.insert(name, PlainFunction { declaration: leaf.span, nested });
        }
    }
    found
}

fn covers(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

impl SerializableScopeCheck {
    fn closures(root: &SyntaxNode, imports: &BTreeMap<String, String>) -> Vec<Span> {
        calls(root)
            .into_iter()
            .filter(|call| imports.get(&call.callee).is_some_and(|member| is_hook_name(member) && member.ends_with('$')))
            .flat_map(|call| call.arguments.into_iter().filter_map(|argument| function_of(argument).map(|function| function.span)).collect::<Vec<_>>())
            .collect()
    }

    fn handlers(root: &SyntaxNode) -> Vec<(String, Span)> {
        visits(root, &|kind| kind == "jsxAttribute")
            .into_iter()
            .filter_map(|visit| {
                let attribute = visit.node;
                let name = leaf_text(first_leaf(attribute)?);
                if !(name.starts_with("on") && name.ends_with('$')) {
                    return None;
                }
                let value = attribute.children.iter().find(|child| child.kind == "jsxAttributeValue")?;
                let leaves = ward_analysis_engine::domain::check::leaves(value);
                let inner: Vec<_> = leaves.iter().filter(|leaf| !matches!(leaf_text(leaf), "{" | "}")).collect();
                (inner.len() == 1 && inner[0].kind == "Identifier").then(|| (leaf_text(inner[0]).to_owned(), inner[0].span))
            })
            .collect()
    }
}

impl RuleCheck for SerializableScopeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let imports = imports_from(root, &is_qwik);
        if imports.is_empty() {
            return Vec::new();
        }
        let plain = plain_functions(root);
        let seen = occurrences(root);
        let others = other_counts(&seen);
        let bound_once = |name: &str| plain.contains_key(name) && others.get(name).copied() == Some(1);
        let closures = Self::closures(root, &imports);
        let mut found: Vec<RuleMatch> = seen
            .iter()
            .filter(|o| o.role == Role::Reference && !o.after_dot && bound_once(&o.name))
            .filter(|o| plain[&o.name].nested && !closures.iter().any(|c| covers(c, &plain[&o.name].declaration)))
            .filter(|o| closures.iter().any(|closure| covers(closure, &o.span)))
            .map(|o| RuleMatch::at(o.span, self.captured.replace("{value}", &o.name)))
            .collect();
        found.extend(
            Self::handlers(root)
                .into_iter()
                .filter(|(name, _)| bound_once(name))
                .map(|(name, span)| RuleMatch::at(span, self.handler.replace("{value}", &name))),
        );
        sort_by_start(&mut found);
        found
    }
}
