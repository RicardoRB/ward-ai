//! What a rule run over Rust files knows besides the tree: `allow` and test-code suppressions,
//! scopes with the prelude names, and the control flow that dataflow and taint rules read. The
//! scope rules and the flow lowering share one scope build of each file.

use crate::domain::flow::RustControlFlow;
use crate::domain::scopes::RustScopes;
use crate::domain::suppression::RustSuppression;
use crate::domain::types::MANIFEST;
use crate::infrastructure::facts::CompilerFacts;
use crate::infrastructure::builtins::RustBuiltins;
use std::sync::Arc;
use ward_analysis_api::application::LastScopes;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleCapability;

/// The support of the Rust frontend for the rule engine.
#[must_use]
pub fn rust_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    let scopes: Arc<dyn ScopeAnalysis> =
        Arc::new(LastScopes::new(Arc::new(RustScopes::new(Arc::new(RustBuiltins)))));
    FrontendSupport::new(AnalysisLanguage::Rust, frontend)
        .with_suppression(Arc::new(RustSuppression))
        .with_scopes(Arc::clone(&scopes))
        .with_flow(Arc::new(RustControlFlow::sharing(scopes)))
        .with_type_facts(Arc::new(CompilerFacts::new()))
        .with_manifests([MANIFEST.to_owned()])
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint])
}
