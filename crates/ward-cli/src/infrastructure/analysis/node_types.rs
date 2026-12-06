//! The native type facts of TypeScript and JavaScript, opened over the project root as 0.12.x's
//! `NativeNodeTypes` opens them: the project's source files are walked once on the first query,
//! and declarations are read from the root, never from outside it.

use super::node_dependencies::layout;
use crate::application::analysis::TypeFactsAdapters;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use ward_analysis_api::application::CachedTypeFacts;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::dependency::resolve;
use ward_lang_node::domain::scopes::NodeScopes;
use ward_lang_node::domain::types::files::DeclarationFiles;
use ward_lang_node::domain::types::{NativeNodeTypeFacts, Program};
use ward_lang_node::infrastructure::builtins::NodeBuiltins;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const SKIPPED_DIRECTORIES: [&str; 9] = ["node_modules", ".git", ".ward", "dist", "build", "out", "coverage", "target", ".next"];
const EXTENSIONS: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// The TypeScript and JavaScript facts of a project, one source for both languages.
pub struct NodeTypeFactsAdapters;

impl TypeFactsAdapters for NodeTypeFactsAdapters {
    fn for_project(&self, root: &Path) -> Vec<(AnalysisLanguage, Arc<dyn TypeFacts>)> {
        let facts: Arc<dyn TypeFacts> = Arc::new(NodeTypes { root: absolute(root), facts: OnceLock::new() });
        vec![(AnalysisLanguage::TypeScript, Arc::clone(&facts)), (AnalysisLanguage::JavaScript, facts)]
    }
}

fn absolute(root: &Path) -> PathBuf {
    std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Opens the project on the first query, as 0.12.x does.
struct NodeTypes {
    root: PathBuf,
    facts: OnceLock<CachedTypeFacts>,
}

impl TypeFacts for NodeTypes {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.facts.get_or_init(|| open(&self.root)).facts_of(unit, spans, kinds)
    }
}

fn open(root: &Path) -> CachedTypeFacts {
    let files = project_files(root);
    log::debug!("event=native-node-types-opened files={}", files.len());
    let layout = layout(root, files);
    let project_files = layout.files.clone();
    let frontend: Arc<dyn LanguageFrontend> = Arc::new(NodeFrontend);
    let resolver = Box::new(move |from: &str, specifier: &str| resolve(&layout, from, "static", specifier));
    let program = Program::new(Arc::new(ProjectDeclarationFiles { root: root.to_path_buf() }), Arc::clone(&frontend), &project_files, resolver);
    let scopes = Arc::new(NodeScopes::new(Arc::new(NodeBuiltins::typescript())));
    CachedTypeFacts::new(Arc::new(NativeNodeTypeFacts::new(program, frontend, scopes)), "")
}

/// Parses a file with the frontend of its language, as 0.12.x's shared frontend does.
struct NodeFrontend;

impl LanguageFrontend for NodeFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.language() == AnalysisLanguage::JavaScript { JavaScriptFrontend.parse(unit) } else { TypeScriptFrontend.parse(unit) }
    }
}

/// The TypeScript and JavaScript files under `root`, skipping dependencies, outputs and hidden folders.
fn project_files(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            log::warn!("event=native-node-types-walk-failed");
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && !SKIPPED_DIRECTORIES.contains(&name.as_str()) && !name.starts_with('.') {
                pending.push(entry.path());
            } else if kind.is_file() && EXTENSIONS.iter().any(|extension| name.ends_with(extension)) {
                if let Ok(relative) = entry.path().strip_prefix(root) {
                    found.insert(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    found
}

/// The files of a project as the type resolver reads them. A path that leaves the root, by `..` or
/// by a link, is not readable.
struct ProjectDeclarationFiles {
    root: PathBuf,
}

impl ProjectDeclarationFiles {
    fn inside(&self, path: &str) -> Option<PathBuf> {
        if path.is_empty() || path.starts_with('/') || path.contains("..") {
            return None;
        }
        let resolved = self.root.join(path);
        let real = resolved.canonicalize().ok()?;
        real.starts_with(self.root.canonicalize().ok()?).then_some(resolved)
    }
}

impl DeclarationFiles for ProjectDeclarationFiles {
    fn read(&self, path: &str) -> Option<String> {
        let file = self.inside(path).filter(|file| file.is_file())?;
        if fs::metadata(&file).ok()?.len() > MAX_BYTES {
            return None;
        }
        fs::read_to_string(file).inspect_err(|_| log::debug!("event=declaration-file-unreadable")).ok()
    }

    fn exists(&self, path: &str) -> bool {
        self.inside(path).is_some_and(|file| file.is_file())
    }

    fn list(&self, directory: &str) -> Vec<String> {
        let Some(found) = self.inside(directory).filter(|dir| dir.is_dir()) else {
            return Vec::new();
        };
        let mut names: Vec<String> = fs::read_dir(found).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn a_unit_gets_the_types_its_package_declares_and_nothing_leaves_the_root() {
        let dir = std::env::temp_dir().join(format!("ward-node-types-{}", std::process::id()));
        let root = dir.join("project");
        write(&root, "src/app.ts", "import { load } from \"pkg\";\nconst r = load(1);\n");
        write(&root, "node_modules/pkg/package.json", "{\"types\":\"index.d.ts\"}");
        write(&root, "node_modules/pkg/index.d.ts", "export declare function load(id: number): string;\n");
        write(&root, "dist/skipped.ts", "");
        write(&dir, "outside.d.ts", "");
        assert_eq!(project_files(&root), BTreeSet::from(["src/app.ts".to_owned()]));
        let files = ProjectDeclarationFiles { root: root.clone() };
        assert!(files.read("../outside.d.ts").is_none() && !files.exists("/etc/hosts"));
        assert_eq!(files.list("node_modules/pkg"), ["index.d.ts", "package.json"]);

        let text = fs::read_to_string(root.join("src/app.ts")).unwrap();
        let unit = SourceUnit::new("src/app.ts", AnalysisLanguage::TypeScript, &text).unwrap();
        let at = text.rfind("load(1)").unwrap();
        let span = Span::from_byte_range(&text, at..at + "load(1)".len()).unwrap();
        let adapters = NodeTypeFactsAdapters.for_project(&root);
        assert_eq!(adapters.iter().map(|(language, _)| *language).collect::<Vec<_>>(), [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]);
        let facts = adapters[0].1.facts_of(&unit, std::slice::from_ref(&span), &BTreeSet::from([FactKind::Type]));
        assert_eq!(facts.type_of(&span).map(|ty| ty.display()).as_deref(), Some("string"));
        fs::remove_dir_all(dir).unwrap();
    }
}
