//! The project that the tests of the compiler's facts analyse: files under a minimal manifest, read once
//! so the analyzer loads the standard library for all of them.
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts, WorkLimit};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

const MANIFEST: &str = "[package]\nname = \"app\"\nedition = \"2021\"\n";

/// The units of `files` and the facts the compiler gives for the project they make.
pub fn project(files: &[(&str, &str)]) -> (Vec<SourceUnit>, Arc<dyn TypeFacts>) {
    let units: Vec<SourceUnit> = files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), MANIFEST.to_owned())]);
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
    (units, CompilerFacts::new().for_project(&context).expect("facts of the project"))
}
