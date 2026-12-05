//! What the engine knows of the frontend of one language.
use crate::domain::rule::RuleCapability;
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, LanguageFrontend, SuppressionDeclared};

/// The frontend of a language and the capabilities it provides.
#[derive(Clone)]
pub struct FrontendSupport {
    language: AnalysisLanguage,
    capabilities: BTreeSet<RuleCapability>,
    frontend: Arc<dyn LanguageFrontend>,
    suppression: Arc<dyn FindingSuppression>,
}

/// A suppression that hides nothing.
struct HidesNothing;

struct NoneDeclared;

impl SuppressionDeclared for NoneDeclared {
    fn hides(&self, _rule_id: &str, _span: &Span) -> bool {
        false
    }
}

impl FindingSuppression for HidesNothing {
    fn read(&self, _unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(NoneDeclared)
    }
}

impl FrontendSupport {
    /// A frontend that provides the syntax tree.
    #[must_use]
    pub fn new(language: AnalysisLanguage, frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self {
            language,
            capabilities: BTreeSet::from([RuleCapability::Syntax]),
            frontend,
            suppression: Arc::new(HidesNothing),
        }
    }

    /// The same frontend with more capabilities.
    #[must_use]
    pub fn with_capabilities(mut self, more: impl IntoIterator<Item = RuleCapability>) -> Self {
        self.capabilities.extend(more);
        self
    }

    /// The same frontend with the suppressions its files declare.
    #[must_use]
    pub fn with_suppression(mut self, suppression: Arc<dyn FindingSuppression>) -> Self {
        self.suppression = suppression;
        self
    }

    /// What the files declare acceptable.
    #[must_use]
    pub fn suppression(&self) -> &dyn FindingSuppression {
        self.suppression.as_ref()
    }

    /// The language.
    #[must_use]
    pub const fn language(&self) -> AnalysisLanguage {
        self.language
    }

    /// Whether the frontend provides `capability`.
    #[must_use]
    pub fn provides(&self, capability: RuleCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// The frontend that parses.
    #[must_use]
    pub fn frontend(&self) -> &dyn LanguageFrontend {
        self.frontend.as_ref()
    }
}
