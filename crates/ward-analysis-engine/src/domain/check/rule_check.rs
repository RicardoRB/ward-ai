//! One check of a declarative rule.
use crate::domain::flow::taint::{FileSurface, ProjectShared, RoundStore};
use crate::domain::views::UnitViews;
use std::hash::Hasher;
use crate::domain::rule::{FactNeed, FileSummaries, ProjectFiles, ProjectMatch, RuleMatch};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(any(test, feature = "verify-shared"))]
use ward_analysis_api::domain::ir::ControlFlowGraph;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// One check of a declarative rule, run over the syntax tree of a source unit.
pub trait RuleCheck: Send + Sync {
    /// The places in `root`, the tree of `unit`, where the check fails, in source order.
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch>;

    /// The node kinds the check reads; none by default.
    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }

    /// What the check reads from the type facts; nothing by default.
    fn needs(&self) -> FactNeed {
        FactNeed::none()
    }

    /// Like [`Self::matches`], given the scopes and graphs of the unit; a check that reads neither
    /// ignores them.
    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        _views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.matches(root, unit)
    }

    /// Like [`Self::matches`], given the type facts the check asked for. A fact the resolver could
    /// not answer is unknown, and a check reports nothing that depends on it.
    fn matches_typed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        _types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        self.matches(root, unit)
    }

    /// Like [`Self::matches_typed`], with the scopes and graphs of the unit; a check that reads both
    /// overrides it, and its rule has a capability that builds them.
    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        types: &UnitTypeFacts,
        _views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.matches_typed(root, unit, types)
    }

    /// Prepares what the check reads about the whole project from the graphs of every file of its
    /// languages, which `_shared` holds with what the checks that read the same graphs share,
    /// before any unit runs; nothing by default.
    fn prepare_project(&self, _shared: &ProjectShared, _rounds: Option<&RoundStore<'_>>) {}

    /// Verify mode: what [`Self::prepare_project`] made of the slim graphs that differs from what
    /// it makes of `full`, the same graphs with all their nodes; nothing by default.
    #[cfg(any(test, feature = "verify-shared"))]
    fn project_difference(&self, _full: &[ControlFlowGraph]) -> Option<String> {
        None
    }

    /// Writes what the check of a unit reads from the graphs of another file, `surface`, after
    /// [`Self::prepare_project`]; a check that reads no other file writes nothing.
    fn write_surface(&self, _surface: &FileSurface<'_>, _hasher: &mut dyn Hasher) {}

    /// Writes what the check of the unit whose graphs are `surface` reads about it from the whole
    /// project, such as the values that other files pass to its methods, after
    /// [`Self::prepare_project`]; whether it wrote anything, which nothing does by default.
    fn write_reads(&self, _surface: &FileSurface<'_>, _hasher: &mut dyn Hasher) -> bool {
        false
    }
}

/// A check that is a fact about several files, run once after the per-unit rules.
pub trait ProjectCheck: Send + Sync {
    /// The matches over the trees of every file of the rule's languages, by path.
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch>;

    /// Like [`Self::project`], given the manifest files of the project; a check that reads none
    /// ignores them.
    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        _files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        self.project(trees)
    }

    /// The summaries the check reads in place of the trees; none by default, and then it gets the
    /// trees.
    fn summaries(&self) -> Option<&dyn FileSummaries> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, Span};

    struct Once;

    impl RuleCheck for Once {
        fn matches(&self, root: &SyntaxNode, _: &SourceUnit) -> Vec<RuleMatch> {
            vec![RuleMatch::at(root.span, "once".to_owned())]
        }
    }

    #[test]
    fn a_check_that_reads_no_views_gives_its_typed_matches() {
        let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, "class A {}").expect("unit");
        let root = SyntaxNode::leaf("x", Span::new(1, 1, 1, 2, 0, 1).expect("span"));
        let views = UnitViews::default();
        let found = Once.matches_typed_viewed(&root, &unit, &UnitTypeFacts::default(), &views);
        assert_eq!(found.len(), 1);
    }
}
