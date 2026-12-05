//! The dependency analysis of C# files: each file is summarised by the namespaces it declares and
//! the namespaces it imports, and linked to the files that declare them.

use crate::application::analysis::DependencyAdapters;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_csharp::domain::dependency::{CSharpFileSummarizer, CSharpNamespaceResolver};

/// The C# dependency support of a project.
pub struct CSharpDependencyAdapters;

impl DependencyAdapters for CSharpDependencyAdapters {
    fn for_project(&self, _root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        if units.iter().all(|unit| unit.language() != AnalysisLanguage::CSharp) {
            return Vec::new();
        }
        vec![DependencySupport {
            language: AnalysisLanguage::CSharp,
            summarizer: Arc::new(CSharpFileSummarizer),
            resolver: Arc::new(CSharpNamespaceResolver),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(path: &str, language: AnalysisLanguage) -> SourceUnit {
        SourceUnit::new(path, language, "").expect("unit")
    }

    #[test]
    fn only_a_project_with_csharp_files_gets_the_csharp_support() {
        let adapters = CSharpDependencyAdapters;
        assert!(adapters.for_project(Path::new("."), &[unit("a.py", AnalysisLanguage::Python)]).is_empty());
        let support = adapters.for_project(Path::new("."), &[unit("A.cs", AnalysisLanguage::CSharp)]);
        assert_eq!(support.iter().map(|s| s.language).collect::<Vec<_>>(), [AnalysisLanguage::CSharp]);
    }
}
