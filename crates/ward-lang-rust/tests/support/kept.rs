//! A cache in memory, for the tests of the compiler facts.
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use ward_analysis_api::domain::port::AnalysisCache;

/// What a run wrote, by key.
#[derive(Default)]
pub(super) struct Kept(pub(super) Mutex<BTreeMap<String, String>>);

impl AnalysisCache for Kept {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key.to_owned(), value.to_owned());
    }
}
