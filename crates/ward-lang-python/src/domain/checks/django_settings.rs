//! Unsafe Django settings, read only in a file that is a Django settings module.
use super::helpers::of_kinds;
use super::support::Hit;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, text};

pub(super) fn shapes(sources: &[&str]) -> Vec<Shape> {
    sources
        .iter()
        .filter_map(|source| match Shape::parse(source) {
            Ok(shape) => Some(shape),
            Err(error) => {
                log::error!("event=builtin-shape-invalid reason={error}");
                None
            }
        })
        .collect()
}

static UNSAFE: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        r"(expr_stmt #DEBUG '=' 'True')",
        r#"(expr_stmt #SECRET_KEY '=' STRING/^["'][^"']+["']$/)"#,
        r#"(expr_stmt #ALLOWED_HOSTS '=' (atom '[' STRING/^["']\*["']$/ ']'))"#,
        r"(expr_stmt #SESSION_COOKIE_SECURE|CSRF_COOKIE_SECURE|SESSION_COOKIE_HTTPONLY|CSRF_COOKIE_HTTPONLY|SECURE_SSL_REDIRECT '=' 'False')",
    ])
});

/// Names only a Django settings module assigns.
static DJANGO_NAMES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        r"(expr_stmt #INSTALLED_APPS|ROOT_URLCONF|WSGI_APPLICATION|ASGI_APPLICATION|MIDDLEWARE|DATABASES|STATIC_URL|DEFAULT_AUTO_FIELD|ALLOWED_HOSTS|CSRF_COOKIE_SECURE|CSRF_COOKIE_HTTPONLY|SECURE_SSL_REDIRECT '=' _)",
    ])
});

fn is_settings_path(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let stem = parts.next().map_or("", |file| file.strip_suffix(".py").unwrap_or(file));
    stem == "settings"
        || stem.starts_with("settings_")
        || stem.ends_with("_settings")
        || parts.any(|directory| directory == "settings")
}

fn imports_django(statement: &str) -> bool {
    let module = statement
        .strip_prefix("from")
        .or_else(|| statement.strip_prefix("import"))
        .and_then(|rest| rest.strip_prefix("django"));
    module.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ',']) || rest.starts_with("import") || rest.starts_with("as"))
}

fn is_django_settings(root: &SyntaxNode, unit: &SourceUnit) -> bool {
    is_settings_path(unit.path())
        || of_kinds(root, &["import_from", "import_name", "expr_stmt"])
            .iter()
            .any(|visit| {
                if visit.node.kind == "expr_stmt" {
                    DJANGO_NAMES.iter().any(|shape| shape.matches(visit.node))
                } else {
                    imports_django(&text(visit.node))
                }
            })
}

/// An unsafe setting in a Django settings module: debug on, a literal secret key, every host
/// allowed, or a cookie or redirect protection off.
#[must_use]
pub fn django_insecure_settings(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    if !is_django_settings(root, unit) {
        return Vec::new();
    }
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|visit| UNSAFE.iter().any(|shape| shape.matches(visit.node)))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
