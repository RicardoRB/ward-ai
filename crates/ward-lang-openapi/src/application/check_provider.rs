//! The checks of the OpenAPI rules: one project check per implemented rule, named `openapi-`
//! followed by the rule name, so a rule body is `check = "openapi-operation-operation-id"`.
use super::project_check::OpenApiProjectCheck;
use crate::domain::rule::{self, OpenApiRule};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckGroup, CheckProvider};

/// Contributes the OpenAPI checks to the check registry.
pub struct OpenApiCheckProvider;

impl CheckProvider for OpenApiCheckProvider {
    fn name(&self) -> &str {
        "openapi"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        rule::groups()
            .into_iter()
            .map(|(group, rules)| CheckGroup::new(group, rules.iter().map(|(name, check)| (format!("openapi-{name}"), project_check(*check)))))
            .collect()
    }
}

fn project_check(check: OpenApiRule) -> CheckFactory {
    CheckFactory::new(move |_| Ok(BuiltCheck::Project(Box::new(OpenApiProjectCheck::new(check)))))
}

/// The providers of this crate, for the registry of an engine.
#[must_use]
pub fn openapi_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(OpenApiCheckProvider)]
}
