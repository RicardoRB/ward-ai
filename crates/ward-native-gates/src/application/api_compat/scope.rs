//! Which types the gate holds to their API: the `include` prefixes and the `modules` option.

use crate::domain::api_compat::{ApiCompatOptions, owner};
use std::collections::HashSet;
use ward_analysis_api::domain::api::ApiType;

fn matches(prefix: &str, type_name: &str) -> bool {
    type_name == prefix || type_name.starts_with(&format!("{prefix}."))
}

/// Fails when an `include` prefix names no baseline type or a `modules` entry is no module.
pub(super) fn require(
    options: &ApiCompatOptions,
    baseline: &[ApiType],
    modules: (&[String], &[String]),
) -> Result<(), String> {
    for prefix in &options.include {
        if !baseline.iter().any(|t| matches(prefix, &t.name)) {
            return Err(format!(
                "The include prefix '{prefix}' of api-compat matches no type at the baseline; check the package name."
            ));
        }
    }
    for module in &options.modules {
        if !modules.0.contains(module) && !modules.1.contains(module) {
            return Err(format!(
                "The module '{module}' of api-compat is not a module of the build at the baseline or in the working tree; check the directory."
            ));
        }
    }
    Ok(())
}

/// The names of the types in scope: included, and in a selected module.
pub(super) struct Scope {
    include: Vec<String>,
    restrict: bool,
    named: HashSet<String>,
}

impl Scope {
    pub(super) fn of(options: &ApiCompatOptions, baseline: &[ApiType], modules: &[String]) -> Self {
        let restrict = !options.modules.is_empty();
        let named = baseline
            .iter()
            .filter(|t| !restrict || options.modules.contains(&owner(&t.location.path, modules)))
            .map(|t| t.name.clone())
            .collect();
        Self { include: options.include.clone(), restrict, named }
    }

    pub(super) fn contains(&self, type_name: &str) -> bool {
        let included = self.include.is_empty() || self.include.iter().any(|p| matches(p, type_name));
        included && (!self.restrict || self.named.contains(type_name))
    }
}
