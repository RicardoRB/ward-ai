//! What the project-check tests share: the trees of some TypeScript sources and the manifests.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::rule::ProjectFiles;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;

/// The syntax tree of each `(path, text)` TypeScript source, by path.
pub fn trees(sources: &[(&str, &str)]) -> BTreeMap<String, SyntaxNode> {
    sources
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("unit");
            ((*path).to_owned(), TypeScriptFrontend.parse(&unit).tree)
        })
        .collect()
}

/// The manifests `(path, text)` as the project files of a check.
pub fn files(manifests: &[(&str, &str)]) -> ProjectFiles {
    ProjectFiles::new(manifests.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
}
