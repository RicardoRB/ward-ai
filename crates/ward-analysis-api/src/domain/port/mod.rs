//! The contracts frontends, caches and resolvers implement; adapters live in infrastructure.

mod analysis;
mod failure;
mod work;
mod work_limit;
mod work_order;

pub use analysis::{
    AnalysisCache, BuiltinNames, ControlFlowLowering, ControlFlowResult, DependencyResolver,
    DependencySupport, FileSummarizer, FindingSuppression, LanguageFrontend, NodeCount, ProjectHides, NoScopes, ParseResult,
    OutsideReads, ProjectContext, ScopeAnalysis, SuppressionDeclared, TypeFacts, TypeResolver,
};
pub use failure::AnalysisFailed;
pub use work::{FileWork, FilePhase, UntimedFileWork, phase, time};
pub use work_limit::WorkLimit;
