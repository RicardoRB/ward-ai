//! The checks of the OpenAPI rules: one project check per implemented rule, named `openapi-`
//! followed by the rule name, so a rule body is `check = "openapi-operation-operation-id"`.
use super::project_check::OpenApiProjectCheck;
use crate::domain::rule;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider};

/// Contributes the OpenAPI checks to the check registry.
pub struct OpenApiCheckProvider;

impl CheckProvider for OpenApiCheckProvider {
    fn name(&self) -> &str {
        "openapi"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        rule::all()
            .into_iter()
            .map(|(name, check)| {
                let factory = CheckFactory::new(move |_| {
                    Ok(BuiltCheck::Project(Box::new(OpenApiProjectCheck::new(check))))
                });
                (format!("openapi-{name}"), factory)
            })
            .collect()
    }
}

/// The providers of this crate, for the registry of an engine.
#[must_use]
pub fn openapi_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(OpenApiCheckProvider)]
}
