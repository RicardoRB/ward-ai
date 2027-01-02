//! The checks of the Android rules, named `android-` followed by what they look for.
//! Each group of checks is a module of `checks` that names its checks; the provider only joins the groups.
use super::checks;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, CheckGroup, CheckProvider};

/// Contributes the Android checks to the check registry.
pub struct AndroidCheckProvider;

impl CheckProvider for AndroidCheckProvider {
    fn name(&self) -> &str {
        "android"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        checks::groups()
    }
}

/// The providers of this crate, for the registry of an engine.
#[must_use]
pub fn android_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(AndroidCheckProvider)]
}
