//! A project check over facts of each file. The engine keeps the facts of a file in the analysis
//! cache as text, so a run parses only the files that changed, and holds no tree.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ward_analysis_api::domain::error::InvalidArgument;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::ProjectMatch;

/// The number of this form of the text of every check; another one is read as no facts. Raise it
/// when what a check keeps of a file, or how it is written, changes.
const FORMAT: u32 = 1;

/// What a project check reads of each file, and how it joins the files.
pub trait FactsCheck: Send + Sync {
    /// What the check keeps of one file.
    type Facts: Serialize + DeserializeOwned;

    /// The facts of the file whose tree is `root`. They depend on nothing but the tree.
    fn read(&self, root: &SyntaxNode) -> Self::Facts;

    /// The findings over the facts of every file, by path.
    fn report(&self, files: BTreeMap<&str, Self::Facts>) -> Vec<ProjectMatch>;
}

/// The project check of a [`FactsCheck`], which the engine runs over cached summaries.
pub struct OverFacts<C>(pub C);

impl<C: FactsCheck> ProjectCheck for OverFacts<C> {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.0.report(trees.iter().map(|(path, root)| (path.as_str(), self.0.read(root))).collect())
    }

    fn summaries(&self) -> Option<&dyn FileSummaries> {
        Some(self)
    }
}

impl<C: FactsCheck> FileSummaries for OverFacts<C> {
    fn summarize(&self, root: &SyntaxNode) -> String {
        encode(&self.0.read(root))
    }

    fn is_readable(&self, summary: &str) -> bool {
        decode::<C::Facts>(summary).is_some()
    }

    fn join(&self, summaries: &BTreeMap<String, String>) -> Vec<ProjectMatch> {
        self.0.report(summaries.iter().filter_map(|(path, summary)| Some((path.as_str(), decode(summary)?))).collect())
    }
}

/// The text [`decode`] reads.
fn encode<F: Serialize>(facts: &F) -> String {
    serde_json::to_string(&(FORMAT, facts)).unwrap_or_default()
}

/// The facts that `text` holds, or none when it is not the text of facts of this format.
#[must_use]
pub fn decode<F: DeserializeOwned>(text: &str) -> Option<F> {
    let (format, facts): (u32, F) = serde_json::from_str(text).ok()?;
    (format == FORMAT).then_some(facts)
}

/// A span, written as its six numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[usize; 6]", into = "[usize; 6]")]
pub struct Place(pub Span);

impl TryFrom<[usize; 6]> for Place {
    type Error = InvalidArgument;

    fn try_from([start_line, start_column, end_line, end_column, start, end]: [usize; 6]) -> Result<Self, InvalidArgument> {
        Span::new(start_line, start_column, end_line, end_column, start, end).map(Self)
    }
}

impl From<Place> for [usize; 6] {
    fn from(Place(span): Place) -> Self {
        [span.start_line(), span.start_column(), span.end_line(), span.end_column(), span.start_offset(), span.end_offset()]
    }
}
