//! The declarative checks that only Java rules use, and the providers a Java run registers.
mod api;
mod bugs;
mod bugs_declared;
mod companions;
mod compat;
mod configured;
mod configured_text;
mod contracts;
mod declaration_rules;
mod declared_state;
mod flowed;
mod javadoc_tags;
mod kotlin;
mod member_rules;
pub mod kotlin_taint;
mod leftovers;
mod misc;
mod modern_java;
mod modifiers;
mod modules;
mod nullness;
mod numeric;
mod serial_types;
mod singles;
mod source_style;
mod statements;
mod style;
mod symbols;
mod targets;
pub mod taint;
mod typed;
mod typed_declared;

use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_engine::application::rule::{
    CheckFactory, CheckProvider, CoreCheckProvider, SpecSource, TaintCheckProvider,
};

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
        all.extend(companions::checks());
        all.extend(flowed::checks());
        all.extend(kotlin::checks());
        all.extend(declared_state::checks());
        all.extend(nullness::checks());
        all.extend(serial_types::checks());
        all.extend(singles::checks());
        all.extend(modules::checks());
        all.extend(leftovers::checks());
        all.extend(javadoc_tags::checks());
        all.extend(declaration_rules::checks());
        all.extend(contracts::checks());
        all.extend(member_rules::checks());
        all.extend(targets::checks());
        all.extend(compat::checks());
        all.extend(configured::checks());
        all.extend(configured_text::checks());
        all.extend(numeric::checks());
        all.extend(api::checks());
        all.extend(misc::checks());
        all.extend(style::checks());
        all.extend(symbols::checks());
        all.extend(bugs::checks());
        all.extend(bugs_declared::checks());
        all.extend(modifiers::checks());
        all.extend(source_style::checks());
        all.extend(modern_java::checks());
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

/// Every provider a run over Kotlin files registers: the shared checks, the JVM ones, then taint
/// over the Java and Kotlin specifications.
#[must_use]
pub fn kotlin_providers() -> Vec<Box<dyn CheckProvider>> {
    let java = taint::java_spec_source();
    let kotlin = kotlin_taint::kotlin_spec_source();
    let specs: SpecSource = Arc::new(move |path: &str| java(path).or_else(|| kotlin(path)));
    vec![
        Box::new(CoreCheckProvider),
        Box::new(JvmCheckProvider),
        Box::new(TaintCheckProvider::new(specs)),
    ]
}
