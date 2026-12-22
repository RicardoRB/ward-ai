//! Unsafe Flask settings, read on an object that is a Flask application or its configuration.
use super::django_settings::shapes;
use super::helpers::{defined_name, of_kinds};
use super::resolution::{Declared, imports_package, parameter_in};
use super::support::Hit;
use crate::domain::summary::origins::Origins;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit, leaves, spaced_text, text};

static UNSAFE: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        r#"(expr_stmt (atom_expr NAME (trailer '.' #config) (trailer '[' STRING/^["'](?:SESSION_COOKIE_SECURE|SESSION_COOKIE_HTTPONLY|REMEMBER_COOKIE_SECURE|REMEMBER_COOKIE_HTTPONLY)["']$/ ']')) '=' 'False')"#,
        r#"(expr_stmt (atom_expr NAME (trailer '.' #secret_key)) '=' STRING/^["'][^"']+["']$/)"#,
        r#"(expr_stmt (atom_expr NAME (trailer '.' #config) (trailer '[' STRING/^["']SECRET_KEY["']$/ ']')) '=' STRING/^["'][^"']+["']$/)"#,
        r"(expr_stmt (atom_expr NAME (trailer '.' #config) (trailer '.' #update) (trailer '(' (^ (argument NAME/^(?:SESSION|REMEMBER)_COOKIE_(?:SECURE|HTTPONLY)$/ '=' 'False')) ..)))",
    ])
});

const FLASK: &str = "flask";

/// Whether the module a name stands for is Flask.
fn is_flask(module: Option<String>) -> bool {
    module.is_some_and(|module| module == FLASK)
}

/// Whether a name of `written` stands for something of Flask, or is one of the classes the file
/// derives from it.
fn names_flask(written: &str, origins: &Origins, subclasses: &BTreeSet<String>) -> bool {
    written
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .any(|name| subclasses.contains(name) || is_flask(origins.resolve(name).split('.').next().map(str::to_owned)))
}

/// The name an application is usually given.
fn app_like(name: &str) -> bool {
    name == "app" || name == "application" || name.ends_with("_app")
}

/// The classes of the file, each with whether it derives from Flask.
fn local_classes(root: &SyntaxNode, origins: &Origins) -> BTreeMap<String, bool> {
    let mut found = BTreeMap::new();
    for visit in of_kinds(root, &["classdef"]) {
        let Some(name) = defined_name(visit.node) else { continue };
        let bases: Vec<String> = visit.node.children.iter().filter(|c| c.kind != "block").map(spaced_text).collect();
        let derives: BTreeSet<String> = found.iter().filter(|(_, flask)| **flask).map(|(n, _): (&String, &bool)| n.clone()).collect();
        let flask = names_flask(&bases.join(" ").replace(" . ", "."), origins, &derives);
        found.insert(name, flask);
    }
    found
}

/// The local names bound to a call of a plain name, as `server = create_app()`.
fn local_calls(root: &SyntaxNode) -> BTreeMap<String, String> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let words: Vec<String> = leaves(visit.node).into_iter().map(text).collect();
            match words.as_slice() {
                [name, equals, callee, open, ..] if equals == "=" && open == "(" => Some((name.clone(), callee.clone())),
                _ => None,
            }
        })
        .collect()
}

/// What the file says about its objects.
struct Objects {
    origins: Origins,
    classes: BTreeMap<String, bool>,
    calls: BTreeMap<String, String>,
}

impl Objects {
    fn of(root: &SyntaxNode) -> Self {
        let origins = Origins::of(root);
        let classes = local_classes(root, &origins);
        Self { origins, classes, calls: local_calls(root) }
    }

    /// Whether the object a setting is assigned on is known to be a Flask application or its
    /// configuration: Flask supplies it, a parameter says so, or it has the name of an application
    /// and nothing says it is something else.
    fn is_flask_app(&self, root: &str, visit: &Visit<'_>) -> bool {
        if let Some(declared) = parameter_in(visit, root) {
            return match declared {
                Declared::Annotated(written) => {
                    let subclasses = self.classes.iter().filter(|(_, flask)| **flask).map(|(name, _)| name.clone()).collect();
                    names_flask(&written, &self.origins, &subclasses)
                }
                Declared::Plain => app_like(root),
            };
        }
        if self.origins.is_imported(root) || self.origins.is_built(root) {
            return is_flask(self.origins.module_of(root));
        }
        match self.calls.get(root) {
            Some(callee) => match self.classes.get(callee) {
                Some(flask) => *flask,
                None => app_like(root) || callee.ends_with("app") || callee.ends_with("application"),
            },
            None => app_like(root),
        }
    }
}

/// A setting that is unsafe in production, on a Flask application or its configuration.
#[must_use]
pub fn flask_insecure_config(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !imports_package(root, FLASK) {
        return Vec::new();
    }
    let objects = Objects::of(root);
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| UNSAFE.iter().any(|shape| shape.matches(visit.node)))
        .filter(|visit| leaves(visit.node).first().is_some_and(|object| objects.is_flask_app(&text(object), visit)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
