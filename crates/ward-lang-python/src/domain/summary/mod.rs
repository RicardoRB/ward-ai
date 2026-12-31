//! What a Python file offers to the rest of the project: its summary.

mod bindings;
mod compiled;
mod definitions;
mod entries;
mod holders;
mod imports;
mod members;
mod names;
mod objects;
pub mod origins;
mod owners;
mod reads;
mod strings;

use super::exports;
use ward_analysis_api::domain::ir::{FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;

/// Summarizes a Python file from its syntax tree: its imports, exported names, declared functions
/// and classes, and used names.
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonFileSummarizer;

impl FileSummarizer for PythonFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        FileSummary {
            path: unit.path().to_owned(),
            exports: exports::exported(tree),
            imports: imports::references(tree),
            declared: definitions::declared(tree),
            used_names: definitions::used_names(tree),
            assigned_names: std::collections::BTreeSet::new(),
            declared_types: std::collections::BTreeSet::new(),
            base_types: std::collections::BTreeSet::new(),
            global_imports: std::collections::BTreeSet::new(),
            types_digest: String::new(),
        }
    }

    fn name_only_patterns(&self) -> &'static [&'static str] {
        &compiled::PATTERNS
    }

    fn names_used<'t>(&self, path: &str, text: &'t str) -> Vec<&'t str> {
        compiled::names_used(path, text)
    }
}
