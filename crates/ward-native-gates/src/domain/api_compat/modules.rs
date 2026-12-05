//! The module (build directory) a type lives in, and types that moved between modules.

use super::change::ApiChange;
use ward_analysis_api::domain::api::ApiType;

/// The kind of a type that moved to another module.
pub const MOVED: &str = "type-module-changed";
const ROOT: &str = "(root)";

/// The longest module directory that holds `path`, empty for the root module.
#[must_use]
pub fn owner(path: &str, modules: &[String]) -> String {
    let mut owner = "";
    for module in modules {
        if path.starts_with(&format!("{module}/")) && module.len() > owner.len() {
            owner = module;
        }
    }
    owner.to_owned()
}

/// The visible baseline types in scope that now live in another module.
#[must_use]
pub fn moved(
    baseline: &[ApiType],
    current: &[ApiType],
    modules: (&[String], &[String]),
    in_scope: &dyn Fn(&str) -> bool,
) -> Vec<ApiChange> {
    let mut changes = Vec::new();
    for type_ in baseline.iter().filter(|t| t.is_visible() && in_scope(&t.name)) {
        let was = owner(&type_.location.path, modules.0);
        let now: Vec<String> = current
            .iter()
            .filter(|c| c.name == type_.name)
            .map(|c| owner(&c.location.path, modules.1))
            .collect();
        if let Some(first) = now.first()
            && !now.contains(&was)
        {
            changes.push(ApiChange {
                kind: MOVED.to_owned(),
                type_name: type_.name.clone(),
                member: String::new(),
                before: format!("module {}", label(&was)),
                after: format!("module {}", label(first)),
                location: type_.location.clone(),
            });
        }
    }
    changes
}

fn label(module: &str) -> &str {
    if module.is_empty() { ROOT } else { module }
}
