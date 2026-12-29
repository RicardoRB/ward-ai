//! The dependency analysis of Python files: each file is summarised by its imports and definitions
//! and linked through the source roots that the project's `pyproject.toml` declares.

use crate::application::analysis::DependencyAdapters;
use crate::infrastructure::project::python_source_roots;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_python::domain::dependency::{PythonDependencyResolver, PythonProjectLayout};
use ward_lang_python::domain::summary::PythonFileSummarizer;

/// The Python dependency support of a project.
pub struct PythonDependencyAdapters;

impl DependencyAdapters for PythonDependencyAdapters {
    /// The files that say where the sources of the project are.
    fn configuration_files(&self) -> &'static [&'static str] {
        &["pyproject.toml", "setup.py", "setup.cfg"]
    }

    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        if units.iter().all(|unit| unit.language() != AnalysisLanguage::Python) {
            return Vec::new();
        }
        let layout = PythonProjectLayout::new(python_source_roots(root));
        vec![DependencySupport {
            language: AnalysisLanguage::Python,
            summarizer: Arc::new(PythonFileSummarizer),
            resolver: Arc::new(PythonDependencyResolver::new(layout)),
        }]
    }
}
