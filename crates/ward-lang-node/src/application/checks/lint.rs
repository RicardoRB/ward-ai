//! The factories of the lint checks.
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::new()
}
