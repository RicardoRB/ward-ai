//! What a rule run over C# files knows besides the tree: `#pragma warning` suppressions, scopes
//! with the .NET builtin names, and the control flow that dataflow and taint rules read.

use crate::domain::flow::CSharpControlFlow;
use crate::domain::scopes::CSharpScopes;
use crate::domain::suppression::CSharpSuppression;
use crate::infrastructure::builtins::CSharpBuiltins;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleCapability;

/// What a project check reads besides the `.cs` units: the project files that say what a project
/// is built from, and the generated sources that no unit is made of.
const PROJECT_FILES: [&str; 6] = ["*.csproj", "Directory.Build.*", "*.Designer.cs", "*.g.cs", "*.g.i.cs", "*ModelSnapshot.cs"];

/// The support of the C# frontend for the rule engine.
#[must_use]
pub fn csharp_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    FrontendSupport::new(AnalysisLanguage::CSharp, frontend)
        .with_suppression(Arc::new(CSharpSuppression))
        .with_scopes(Arc::new(CSharpScopes::new(Arc::new(CSharpBuiltins))))
        .with_flow(Arc::new(CSharpControlFlow))
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint])
        .with_manifests(PROJECT_FILES.map(str::to_owned))
}
