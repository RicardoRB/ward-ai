//! The dependency analysis of Rust files: each file is summarised by the modules it names and
//! linked through the crates of the project's Cargo manifests (the root package and each workspace
//! member, each with `src` as its source directory). Reads only: cargo never runs.

use crate::application::analysis::DependencyAdapters;
use crate::infrastructure::project::{CARGO_MANIFEST, cargo_members, cargo_package_name};
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_rust::domain::dependency::{
    RustCrate, RustDependencyResolver, RustFileSummarizer, RustProjectLayout,
};

/// The Rust dependency support of a project.
pub struct RustDependencyAdapters;

impl DependencyAdapters for RustDependencyAdapters {
    fn configuration_files(&self) -> &'static [&'static str] {
        &["Cargo.toml"]
    }

    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        if units.iter().all(|unit| unit.language() != AnalysisLanguage::Rust) || !root.join(CARGO_MANIFEST).is_file() {
            return Vec::new();
        }
        vec![DependencySupport {
            language: AnalysisLanguage::Rust,
            summarizer: Arc::new(RustFileSummarizer),
            resolver: Arc::new(RustDependencyResolver::new(layout(root))),
        }]
    }
}

/// The crates of the root: its own package, then each member of its workspace.
fn layout(root: &Path) -> RustProjectLayout {
    let crates = std::iter::once(root.to_path_buf())
        .chain(cargo_members(root))
        .filter_map(|directory| {
            let name = cargo_package_name(&directory)?;
            let sources = directory.join("src");
            let relative = sources.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            Some(RustCrate { name: name.replace('-', "_"), source_directory: relative })
        })
        .collect();
    RustProjectLayout::new(crates)
}

#[cfg(test)]
mod tests {
    use super::RustDependencyAdapters;
    use crate::application::analysis::DependencyAdapters;
    use std::fs;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, Reference, SourceUnit, Span};

    #[test]
    fn a_workspace_links_its_member_crates_and_a_project_without_rust_gets_nothing() {
        let base = std::env::temp_dir().join(format!("ward-rust-deps-{}", std::process::id()));
        let root = base.join("project");
        let empty = base.join("empty");
        fs::create_dir_all(&empty).expect("dir");
        fs::create_dir_all(&root).expect("dir");
        fs::write(root.as_path().join("Cargo.toml"), "[package]\nname = \"my-app\"\n[workspace]\nmembers = [\"util\"]\n").expect("write");
        fs::create_dir_all(root.as_path().join("util")).expect("dir");
        fs::write(root.as_path().join("util/Cargo.toml"), "[package]\nname = \"util\"\n").expect("write");
        let unit = SourceUnit::new("src/main.rs", AnalysisLanguage::Rust, "").expect("unit");
        let support = RustDependencyAdapters.for_project(root.as_path(), &[unit]);
        assert_eq!(support.len(), 1);
        let reference = Reference { specifier: "util::f".to_owned(), span: Span::NOWHERE, deferred: false };
        let summaries = [
            FileSummary::declarations("src/main.rs", vec![], vec![reference], vec![]),
            FileSummary::declarations("util/src/lib.rs", vec![], vec![], vec![]),
        ];
        let edges = support[0].resolver.resolve(&summaries);
        assert_eq!(edges.iter().map(|e| e.to.as_str()).collect::<Vec<_>>(), ["util/src/lib.rs"]);
        let python = SourceUnit::new("a.py", AnalysisLanguage::Python, "").expect("unit");
        assert!(RustDependencyAdapters.for_project(root.as_path(), &[python]).is_empty());
        let unit = SourceUnit::new("src/main.rs", AnalysisLanguage::Rust, "").expect("unit");
        assert!(RustDependencyAdapters.for_project(&empty, &[unit]).is_empty());
        fs::remove_dir_all(&base).expect("cleaned");
    }
}
