//! A rule ready to run, and the port that builds it.
use super::{FactNeed, ProjectFiles, ProjectMatch, RuleDefinition, RuleMatch};
use crate::domain::flow::taint::{FileSurface, ProjectShared, RoundStore};
use crate::domain::views::UnitViews;
use std::hash::Hasher;
use std::collections::BTreeMap;
#[cfg(any(test, feature = "verify-shared"))]
use ward_analysis_api::domain::ir::ControlFlowGraph;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// A project check that reads a small summary of each file instead of every tree. The engine keeps
/// the summaries of a file in the analysis cache by its path and text, so a run parses only the
/// files that have none yet, and holds no tree once it has summarized it. The checks that read the
/// same languages share one parse and one entry for each file.
pub trait FileSummaries: Send + Sync {
    /// What the check reads from the file whose tree is `root`, as text. It depends on nothing but
    /// the tree.
    fn summarize(&self, root: &SyntaxNode) -> String;

    /// Whether `summary`, read from the cache, is one that this version of the check writes; one
    /// that is not is built again.
    fn is_readable(&self, summary: &str) -> bool;

    /// The matches over the summary of every file of the rule's languages, by path.
    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch>;

    /// Like [`Self::join`], given the manifest files of the project; a check that reads none
    /// ignores them.
    fn join_with_files(&self, summaries: &BTreeMap<String, String>, _files: &ProjectFiles) -> Vec<ProjectMatch> {
        self.join(summaries)
    }

    /// Like [`Self::join_with_files`], with how sure each match is; a check whose matches are all
    /// certain, the default, ignores it. The engine calls this one.
    fn join_certain(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<(ProjectMatch, Certainty)> {
        self.join_with_files(summaries, files).into_iter().map(|found| (found, Certainty::High)).collect()
    }

    /// The name of the summary that this check reads, when other checks read the same one: the
    /// checks that give one name write the same text for a file, and the engine builds and keeps
    /// it once. By default a check's summary is its own.
    fn shared_as(&self) -> Option<&'static str> {
        None
    }
}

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
    fn prepare_project(&self, _shared: &ProjectShared, _rounds: Option<&RoundStore<'_>>) {}

    /// Verify mode: panics, naming the rule and what differs, when [`Self::prepare_project`] made
    /// of the slim graphs what it does not make of `full`, the same graphs with all their nodes;
    /// a rule that prepares nothing has nothing to compare.
    #[cfg(any(test, feature = "verify-shared"))]
    fn assert_project_pass(&self, _full: &[ControlFlowGraph]) {}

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

    /// The summaries a project rule reads in place of the trees; none by default.
    fn summaries(&self) -> Option<&dyn FileSummaries> {
        None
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

    /// Like `compile`, for a rule that the run will hold: what equal rules hold may be shared.
    ///
    /// # Errors
    /// Fails as `compile` does.
    fn compile_held(&self, definition: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
        self.compile(definition)
    }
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
        let views = UnitViews::default();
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
