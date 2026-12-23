//! What Java test code is: the files the `sources = "test"` rule parameter takes. A rule with
//! `test-code = "skip"` drops its matches there (ADR 0001, #1375).
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, SuppressionDeclared};
use ward_analysis_engine::domain::check::Sources;

/// Marks the findings of a test source as test code, and hides nothing.
pub struct JavaTestCode;

struct Marked(bool);

impl SuppressionDeclared for Marked {
    fn hides(&self, _rule_id: &str, _span: &Span) -> bool {
        false
    }

    fn is_test_code(&self, _span: &Span) -> bool {
        self.0
    }
}

impl FindingSuppression for JavaTestCode {
    fn read(&self, unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(Marked(Sources::Test.admits(unit.path())))
    }
}
