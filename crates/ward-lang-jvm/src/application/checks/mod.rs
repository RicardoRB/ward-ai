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
    CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider, SpecSource, TaintCheckProvider,
};

/// The checks of the JVM module. Each family is a group: its module names its checks, and
/// [`JvmCheckProvider`] only joins the groups.
#[derive(Debug, Clone, Copy, Default)]
pub struct JvmCheckProvider;

impl CheckProvider for JvmCheckProvider {
    fn name(&self) -> &str {
        "jvm"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        let mut groups = vec![
            CheckGroup::new("typed", typed::checks()),
            CheckGroup::new("companions", companions::checks()),
            CheckGroup::new("flowed", flowed::checks()),
            CheckGroup::new("declared_state", declared_state::checks()),
            CheckGroup::new("nullness", nullness::checks()),
            CheckGroup::new("serial_types", serial_types::checks()),
            CheckGroup::new("singles", singles::checks()),
            CheckGroup::new("modules", modules::checks()),
            CheckGroup::new("leftovers", leftovers::checks()),
            CheckGroup::new("javadoc_tags", javadoc_tags::checks()),
            CheckGroup::new("declaration_rules", declaration_rules::checks()),
            CheckGroup::new("contracts", contracts::checks()),
            CheckGroup::new("member_rules", member_rules::checks()),
            CheckGroup::new("targets", targets::checks()),
            CheckGroup::new("compat", compat::checks()),
            CheckGroup::new("configured", configured::checks()),
            CheckGroup::new("configured_text", configured_text::checks()),
            CheckGroup::new("numeric", numeric::checks()),
            CheckGroup::new("api", api::checks()),
            CheckGroup::new("misc", misc::checks()),
            CheckGroup::new("style", style::checks()),
            CheckGroup::new("symbols", symbols::checks()),
            CheckGroup::new("bugs", bugs::checks()),
            CheckGroup::new("bugs_declared", bugs_declared::checks()),
            CheckGroup::new("modifiers", modifiers::checks()),
            CheckGroup::new("source_style", source_style::checks()),
            CheckGroup::new("modern_java", modern_java::checks()),
        ];
        groups.extend(kotlin::groups());
        groups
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
