//! The declarative checks that every language shares.
use super::registry::{CheckFactory, CheckProvider};
use std::collections::BTreeMap;

/// The shared checks: the generic kinds a rule body selects with `check = "<kind>"`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CoreCheckProvider;

impl CheckProvider for CoreCheckProvider {
    fn name(&self) -> &str {
        "core"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::new()
    }
}
