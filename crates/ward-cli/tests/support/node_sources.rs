//! The sources of a TypeScript or JavaScript corpus, and the frontends that read them with the
//! type facts of the project, as the `ward` gate gives them.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::check::is_generated_source;
use ward_cli::application::analysis::TypeFactsAdapters;
use ward_cli::infrastructure::analysis::NodeTypeFactsAdapters;

const SKIPPED_FOLDERS: [&str; 4] = ["target", "build", "dist", "mutants"];

pub fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&path, files),
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
}

fn language(name: &str) -> Option<AnalysisLanguage> {
    match name.rsplit('.').next()? {
        "ts" | "tsx" | "mts" | "cts" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

/// The sources below `root` whose language `wanted` accepts, with root-relative paths, in path order.
pub fn units(root: &Path, wanted: &dyn Fn(AnalysisLanguage) -> bool) -> Vec<SourceUnit> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let name = path.file_name()?.to_string_lossy().into_owned();
            let folders: Vec<&str> = relative.split('/').collect();
            let skipped = relative.contains("node_modules")
                || name.ends_with(".d.ts")
                || [".min.js", ".min.mjs", ".min.cjs"].iter().any(|end| name.ends_with(end))
                || folders[..folders.len() - 1].iter().any(|folder| SKIPPED_FOLDERS.contains(folder));
            let language = language(&name).filter(|found| !skipped && wanted(*found))?;
            let text = fs::read_to_string(path).ok()?;
            if is_generated_source(&relative, &text) {
                return None;
            }
            SourceUnit::new(&relative, language, &text).ok()
        })
        .collect()
}

/// `frontends` with the native type facts of the project at `root`; without them every typed rule is unknown.
pub fn typed_frontends(frontends: &[FrontendSupport], root: &Path) -> Vec<FrontendSupport> {
    let typed = NodeTypeFactsAdapters::default().for_project(root);
    frontends
        .iter()
        .map(|support| typed.iter().find(|(language, _)| *language == support.language()).map_or_else(|| support.clone(), |(_, facts)| support.clone().with_type_facts(facts.clone())))
        .collect()
}
