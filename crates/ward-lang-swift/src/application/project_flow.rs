//! The control-flow lowering of a Swift project: it first reads which functions the files declare,
//! so that a bare call of one can be followed into its file (see `domain::flow::FunctionNames`).

use crate::domain::flow::{FunctionNames, SwiftControlFlow};
use serde_json::json;
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ProjectContext};

/// The lowering before the project is known.
#[derive(Debug, Default, Clone, Copy)]
pub struct SwiftProjectFlow;

impl ControlFlowLowering for SwiftProjectFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        SwiftControlFlow::default().lower(unit, tree)
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        let units: Vec<&SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Swift).collect();
        let files = project.limit.map(&units, |unit| names_of(unit, project));
        Some(Arc::new(SwiftControlFlow::of_project(FunctionNames::of_files(files))))
    }
}

/// The names that `unit` declares. The file is parsed only when the cache of the run does not hold
/// them for its text.
fn names_of(unit: &SourceUnit, project: &ProjectContext) -> FunctionNames {
    let stored = project.cache.as_ref().map(|cache| (cache, sha256(&format!("swift-functions-2;{};{}", env!("CARGO_PKG_VERSION"), unit.text()))));
    if let Some(known) = stored.as_ref().and_then(|(cache, key)| cache.read(key)).and_then(|text| decode(&text)) {
        return known;
    }
    let parsed = project.frontend.parse(unit);
    let names = FunctionNames::of_file(&parsed.tree);
    if let Some((cache, key)) = stored.filter(|_| parsed.diagnostics.is_empty()) {
        cache.write(&key, &json!([names.globals, names.members, names.calls]).to_string());
    }
    names
}

fn decode(text: &str) -> Option<FunctionNames> {
    let (globals, members, calls) = serde_json::from_str(text).ok()?;
    Some(FunctionNames { globals, members, calls })
}
