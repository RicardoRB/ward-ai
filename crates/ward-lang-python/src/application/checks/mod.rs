//! The declarative checks that only Python rules use, and the providers a Python run registers.
mod simple;

use crate::domain::checks::support::{Find, FindBoxed, FindCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody,
};

/// The checks of the Python module; each family adds its map to [`PythonCheckProvider::checks`].
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonCheckProvider;

/// A check whose rule body is the `message` and nothing else.
pub(crate) fn message_only(find: Find) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, Box::new(find));
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A check whose finder reads more of the rule body than the `message`.
pub(crate) fn configured(
    build: fn(&RuleBody) -> Result<FindBoxed, BodyError>,
) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build(body)?);
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

impl CheckProvider for PythonCheckProvider {
    fn name(&self) -> &str {
        "python"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let mut all = BTreeMap::new();
        all.extend(simple::checks());
        all
    }
}

/// Every provider a run over Python files registers: the shared checks, then the Python ones.
#[must_use]
pub fn python_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(PythonCheckProvider)]
}
