//! A rule ready to run, and the port that builds it.
use super::{FactNeed, ProjectFiles, ProjectMatch, RuleDefinition, RuleMatch};
use crate::domain::flow::taint::FileSurface;
use crate::domain::views::UnitViews;
use std::hash::Hasher;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// A rule ready to run over syntax trees. A [`RuleMatcher`] builds it from a definition.
pub trait CompiledRule: Send + Sync {
    /// The definition this rule was built from.
    fn definition(&self) -> &RuleDefinition;

    /// The matches in the tree of `unit`.
    ///
    /// # Errors
    /// Fails when the rule cannot run on the tree.
    fn matches(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed>;

    /// Whether a match in test code, as the language's suppression port defines it, is dropped
    /// (`test-code = "skip"` in the body); no rule does by default.
    fn skips_test_code(&self) -> bool {
        false
    }

    /// What the rule reads from the type facts; nothing by default.
    fn needs(&self) -> FactNeed {
        FactNeed::none()
    }

    /// The matches in the tree of `unit`, given the type facts the rule asked for.
    ///
    /// # Errors
    /// Fails when the rule cannot run on the tree.
    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        _types: &UnitTypeFacts,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        self.matches(root, unit)
    }

    /// The matches in the tree of `unit`, given its scopes and graphs.
    ///
    /// # Errors
    /// Fails when the rule cannot run on the tree.
    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        _views: &UnitViews,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        self.matches(root, unit)
    }

    /// The matches given both the type facts and the scopes and graphs of the unit.
    ///
    /// # Errors
    /// Fails when the rule cannot run on the tree.
    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
        _views: &UnitViews,
    ) -> Result<Vec<RuleMatch>, AnalysisFailed> {
        self.matches_typed(root, unit, types)
    }

    /// Prepares what the rule reads about the whole project from the graphs of every file of its
    /// languages, before any unit runs; nothing by default.
    fn prepare_project(&self, _graphs: &[ControlFlowGraph]) {}

    /// Writes what the rule reads from the graphs of another file, `surface`, for the cache key of
    /// every unit that depends on it; nothing by default.
    fn write_surface(&self, _surface: &FileSurface<'_>, _hasher: &mut dyn Hasher) {}

    /// Writes what the rule reads about the unit whose graphs are `surface` from the whole project,
    /// for the cache key of that unit; whether it wrote anything, which nothing does by default.
    fn write_reads(&self, _surface: &FileSurface<'_>, _hasher: &mut dyn Hasher) -> bool {
        false
    }

    /// Whether this rule is a fact about the whole project, run once by [`Self::project`].
    fn is_project(&self) -> bool {
        false
    }

    /// The matches over every file of the rule's languages at once; only a project rule has any.
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    /// Like [`Self::project`], given the manifest files of the project.
    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        _files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        self.project(trees)
    }
}

/// Turns a declarative rule body into a runnable rule. Adapters own the body format, so the
/// engine does not read it.
pub trait RuleMatcher: Send + Sync {
    /// The rule that `definition` describes.
    ///
    /// # Errors
    /// Fails when the body is malformed.
    fn compile(&self, definition: &RuleDefinition)
        -> Result<Box<dyn CompiledRule>, AnalysisFailed>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::RuleCapability;
    use ward_analysis_api::domain::ir::AnalysisLanguage::Java;
    use ward_analysis_api::domain::ir::AnalysisSeverity;

    struct Plain(RuleDefinition);

    impl CompiledRule for Plain {
        fn definition(&self) -> &RuleDefinition {
            &self.0
        }

        fn matches(&self, root: &SyntaxNode, _: &SourceUnit) -> Result<Vec<RuleMatch>, AnalysisFailed> {
            Ok(vec![RuleMatch::at(root.span, "once".to_owned())])
        }
    }

    #[test]
    fn a_rule_that_reads_no_views_gives_its_typed_matches() {
        let definition = RuleDefinition::new("ward:java/x", [Java], RuleCapability::Types, AnalysisSeverity::Warning, "").expect("rule");
        let unit = SourceUnit::new("A.java", Java, "class A {}").expect("unit");
        let root = SyntaxNode::leaf("x", ward_analysis_api::domain::ir::Span::new(1, 1, 1, 2, 0, 1).expect("span"));
        let views = UnitViews { scopes: None, flow: None };
        let found = Plain(definition).matches_typed_viewed(&root, &unit, &UnitTypeFacts::default(), &views).expect("matches");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_rule_keeps_its_matches_in_test_code_unless_it_says_otherwise() {
        let definition = RuleDefinition::new("ward:java/x", [Java], RuleCapability::Syntax, AnalysisSeverity::Warning, "")
            .expect("rule");
        assert!(!Plain(definition).skips_test_code());
    }
}
