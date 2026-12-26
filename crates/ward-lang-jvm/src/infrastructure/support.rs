//! What a rule run over Java files knows besides the tree: scopes with the `java.lang` builtin
//! names, the control flow that dataflow and taint rules read, and which files are test code. Type facts are added by the
//! caller that has a JDK image.

use crate::domain::flow::JavaControlFlow;
use crate::domain::scopes::JavaScopes;
use crate::domain::test_code::JavaTestCode;
use crate::infrastructure::builtins::JavaBuiltins;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleCapability;

/// The support of the Java frontend for the rule engine, without type facts.
#[must_use]
pub fn java_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    FrontendSupport::new(AnalysisLanguage::Java, frontend)
        .with_scopes(Arc::new(JavaScopes::new(Arc::new(JavaBuiltins))))
        .with_flow(Arc::new(JavaControlFlow))
        .with_suppression(Arc::new(JavaTestCode))
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint, RuleCapability::Cfg])
}
