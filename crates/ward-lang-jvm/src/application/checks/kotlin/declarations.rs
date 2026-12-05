//! Builds the Kotlin checks of the `declarations` family from their rule bodies.
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::new()
}
