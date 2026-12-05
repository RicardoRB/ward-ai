//! The declarative checks that only Python rules use, and the providers a Python run registers.
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, CheckProvider, CoreCheckProvider};

/// The checks of the Python module; each family adds its map to [`PythonCheckProvider::checks`].
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonCheckProvider;

impl CheckProvider for PythonCheckProvider {
    fn name(&self) -> &str {
        "python"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::new()
    }
}

/// Every provider a run over Python files registers: the shared checks, then the Python ones.
#[must_use]
pub fn python_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(PythonCheckProvider)]
}
