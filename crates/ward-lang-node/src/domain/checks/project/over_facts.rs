//! How a project check runs: it joins the facts of every file. Over trees it reads the facts first,
//! and the engine keeps them in the cache, one summary of a file for all the checks.

use super::facts::FileFacts;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The name of the summary that every check over facts reads.
const SHARED: &str = "node-file-facts";

/// A project check over the facts of every file.
pub trait FactsCheck: Send + Sync {
    /// The matches over the facts of the files of the rule's languages, by path, and the manifest
    /// files of the project.
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch>;
}

/// The project check of `C`.
#[derive(Debug, Clone)]
pub struct OverFacts<C>(pub C);

impl<C: FactsCheck> ProjectCheck for OverFacts<C> {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let facts = trees.iter().map(|(path, tree)| (path.clone(), FileFacts::read(tree))).collect();
        self.0.join_facts(&facts, files)
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl<C: FactsCheck> FileSummaries for OverFacts<C> {
    fn summarize(&self, root: &SyntaxNode) -> String {
        FileFacts::read(root).encode()
    }

    fn is_readable(&self, summary: &str) -> bool {
        FileFacts::decode(summary).is_some()
    }

    fn shared_as(&self) -> Option<&'static str> {
        Some(SHARED)
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        self.join_with_files(summaries, &ProjectFiles::empty())
    }

    fn join_with_files(&self, summaries: &BTreeMap<String, String>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let facts = summaries.iter().filter_map(|(path, summary)| Some((path.clone(), FileFacts::decode(summary)?))).collect();
        self.0.join_facts(&facts, files)
    }
}
