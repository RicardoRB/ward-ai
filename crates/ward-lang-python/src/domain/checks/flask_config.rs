//! Unsafe Flask settings, read on an object that is a Flask application or its configuration.
use super::django_settings::shapes;
use super::helpers::of_kinds;
use super::resolution::{Declared, annotation_name, imports_package, parameter_in};
use super::support::Hit;
use crate::domain::summary::origins::Origins;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit, leaves, text};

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

/// Whether a parameter annotated `annotation` may be a Flask object: it names a Flask class, or a
/// class the file does not import, which the file leaves unknown.
fn annotated_as_flask(annotation: &str, origins: &Origins) -> bool {
    let name = annotation_name(annotation);
    let root = name.split('.').next().unwrap_or_default();
    !origins.is_imported(root) || is_flask(origins.module_of(root))
}

/// Whether the object a setting is assigned on may be a Flask application or its configuration:
/// not when an import or a call of another library supplies it.
fn may_be_flask(root: &str, visit: &Visit<'_>, origins: &Origins) -> bool {
    if let Some(annotation) = parameter_in(visit, root) {
        return match annotation {
            Declared::Annotated(written) => annotated_as_flask(&written, origins),
            Declared::Plain => true,
        };
    }
    if origins.is_imported(root) || origins.is_built(root) {
        return is_flask(origins.module_of(root));
    }
    true
}

/// A setting that is unsafe in production, on a Flask application or its configuration.
#[must_use]
pub fn flask_insecure_config(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !imports_package(root, FLASK) {
        return Vec::new();
    }
    let origins = Origins::of(root);
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| UNSAFE.iter().any(|shape| shape.matches(visit.node)))
        .filter(|visit| leaves(visit.node).first().is_some_and(|object| may_be_flask(&text(object), visit, &origins)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
