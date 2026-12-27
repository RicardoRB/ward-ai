//! The summary of a TypeScript or JavaScript file with the digest of what the other files read of
//! it besides its graphs, which the keys of their units hold (#1399).

use crate::domain::dependency::NodeFileSummarizer;
use crate::domain::scopes::{comment_globals, flow_declarations};
use crate::domain::types::encoded_declarations;
use std::hash::{DefaultHasher, Hash, Hasher};
use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;

/// [`NodeFileSummarizer`]'s summary with the digest of what the type facts read of the file.
pub struct KeyedNodeSummarizer;

impl FileSummarizer for KeyedNodeSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        NodeFileSummarizer.summarize(unit, tree).with_types(types_digest(unit, tree))
    }
}

/// The declarations that the type facts keep of the file, and the globals that its comments
/// declare, which the scopes of a related file hold. Empty when the declarations cannot be
/// encoded. A digest of another binary only has to differ, so the standard hasher serves.
fn types_digest(unit: &SourceUnit, tree: &SyntaxNode) -> String {
    let Some(declarations) = encoded_declarations(tree, unit.text()) else { return String::new() };
    let mut globals = comment_globals(unit.text());
    if unit.language() == AnalysisLanguage::JavaScript {
        globals.extend(flow_declarations(unit.text()));
    }
    let mut hasher = DefaultHasher::new();
    (declarations, globals).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
