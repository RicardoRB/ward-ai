//! The declarative checks that only Java rules use, and the providers a Java run registers.
mod annotations;
mod calls;
mod casts;
mod classes;
mod collections;
mod concurrency;
mod control_flow;
mod dates;
mod declarations;
mod equality;
mod exceptions;
mod expressions;
mod factories;
mod fields;
mod imports;
mod inheritance;
mod javadoc;
mod kotlin;
pub mod kotlin_taint;
mod layout;
mod libraries;
mod metrics;
mod modifiers;
mod names;
mod nullness;
mod numbers;
mod resources;
mod security;
mod serialization;
mod shapes;
mod strings;
mod switches;
pub mod taint;
mod test_code;
mod unused;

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
            CheckGroup::new("annotations", annotations::checks()),
            CheckGroup::new("calls", calls::checks()),
            CheckGroup::new("casts", casts::checks()),
            CheckGroup::new("classes", classes::checks()),
            CheckGroup::new("collections", collections::checks()),
            CheckGroup::new("concurrency", concurrency::checks()),
            CheckGroup::new("control_flow", control_flow::checks()),
            CheckGroup::new("dates", dates::checks()),
            CheckGroup::new("declarations", declarations::checks()),
            CheckGroup::new("equality", equality::checks()),
            CheckGroup::new("exceptions", exceptions::checks()),
            CheckGroup::new("expressions", expressions::checks()),
            CheckGroup::new("fields", fields::checks()),
            CheckGroup::new("imports", imports::checks()),
            CheckGroup::new("inheritance", inheritance::checks()),
            CheckGroup::new("javadoc", javadoc::checks()),
            CheckGroup::new("layout", layout::checks()),
            CheckGroup::new("libraries", libraries::checks()),
            CheckGroup::new("metrics", metrics::checks()),
            CheckGroup::new("modifiers", modifiers::checks()),
            CheckGroup::new("names", names::checks()),
            CheckGroup::new("nullness", nullness::checks()),
            CheckGroup::new("numbers", numbers::checks()),
            CheckGroup::new("resources", resources::checks()),
            CheckGroup::new("security", security::checks()),
            CheckGroup::new("serialization", serialization::checks()),
            CheckGroup::new("shapes", shapes::checks()),
            CheckGroup::new("strings", strings::checks()),
            CheckGroup::new("switches", switches::checks()),
            CheckGroup::new("test_code", test_code::checks()),
            CheckGroup::new("unused", unused::checks()),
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
