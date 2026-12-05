//! The declarative checks that only Java rules use, and the providers a Java run registers.
mod api;
mod compat;
mod declared_state;
mod flowed;
mod leftovers;
mod misc;
mod modules;
mod nullness;
mod numeric;
mod serial_types;
mod singles;
mod statements;
mod targets;
pub mod taint;
mod typed;

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, CheckProvider, CoreCheckProvider};

/// The checks of the JVM module; each family adds its map to [`JvmCheckProvider::checks`].
#[derive(Debug, Clone, Copy, Default)]
pub struct JvmCheckProvider;

impl CheckProvider for JvmCheckProvider {
    fn name(&self) -> &str {
        "jvm"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let mut all = BTreeMap::new();
        all.extend(typed::checks());
        all.extend(flowed::checks());
        all.extend(declared_state::checks());
        all.extend(nullness::checks());
        all.extend(serial_types::checks());
        all.extend(singles::checks());
        all.extend(modules::checks());
        all.extend(leftovers::checks());
        all.extend(targets::checks());
        all.extend(compat::checks());
        all.extend(numeric::checks());
        all.extend(api::checks());
        all.extend(misc::checks());
        all
    }
}

/// Every provider a run over Java files registers: the shared checks, then the Java ones.
#[must_use]
pub fn java_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(JvmCheckProvider),
        Box::new(taint::java_taint_provider()),
    ]
}
