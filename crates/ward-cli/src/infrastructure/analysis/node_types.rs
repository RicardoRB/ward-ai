//! The native type facts of TypeScript and JavaScript, opened over the project root as 0.12.x's
//! `NativeNodeTypes` opens them: the project's source files are walked once on the first query,
//! and declarations are read from the root, never from outside it. The declarations of a package
//! file are kept under `.ward/cache/types/node` by the hash of its package.

use super::node_dependencies::layout;
use crate::application::analysis::TypeFactsAdapters;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::application::sha256;
use ward_analysis_api::application::CachedTypeFacts;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::dependency::{index_may_be_undefined, resolve};
use ward_lang_node::domain::scopes::NodeScopes;
use ward_lang_node::domain::types::files::{DeclarationCache, DeclarationFiles};
use ward_lang_node::domain::types::{NativeNodeTypeFacts, Program};
use ward_lang_node::infrastructure::builtins::NodeBuiltins;

const CACHE_DIRECTORY: &str = ".ward/cache/types/node";
const PACKAGE_FILES: [&str; 3] = [".d.ts", ".d.mts", ".d.cts"];
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const SKIPPED_DIRECTORIES: [&str; 9] = ["node_modules", ".git", ".ward", "dist", "build", "out", "coverage", "target", ".next"];
const EXTENSIONS: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// The TypeScript and JavaScript facts of a project, one source for both languages.
pub struct NodeTypeFactsAdapters;

impl TypeFactsAdapters for NodeTypeFactsAdapters {
    fn languages(&self) -> &'static [AnalysisLanguage] {
        &[AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]
    }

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
    let layout = Arc::new(layout(root, files));
    let options = Arc::clone(&layout);
    let project_files = layout.files.clone();
    let frontend: Arc<dyn LanguageFrontend> = Arc::new(NodeFrontend);
    let resolver = Box::new(move |from: &str, specifier: &str| resolve(&layout, from, "static", specifier));
    let files = Arc::new(ProjectDeclarationFiles::new(root.to_path_buf()));
    let cache = Arc::new(DiskDeclarationCache { directory: root.join(CACHE_DIRECTORY) });
    let program = Program::new(files, cache, Arc::clone(&frontend), &project_files, resolver);
    let scopes = Arc::new(NodeScopes::new(Arc::new(NodeBuiltins::typescript())));
    let facts = NativeNodeTypeFacts::new(program, frontend, scopes).with_index_option(Box::new(move |path| index_may_be_undefined(&options, path)));
    CachedTypeFacts::new(Arc::new(facts), "")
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
            } else if kind.is_file() && EXTENSIONS.iter().any(|extension| name.ends_with(extension))
                && let Ok(relative) = entry.path().strip_prefix(root) {
                    found.insert(relative.to_string_lossy().replace('\\', "/"));
                }
        }
    }
    found
}

/// The files of a project as the type resolver reads them. A path that leaves the root, by `..` or
/// by a link, is not readable.
struct ProjectDeclarationFiles {
    root: PathBuf,
    /// The root with its links resolved, read once: every lookup compares against it.
    real_root: OnceLock<Option<PathBuf>>,
    hashes: Mutex<HashMap<String, Option<String>>>,
}

impl ProjectDeclarationFiles {
    fn new(root: PathBuf) -> Self {
        Self { root, real_root: OnceLock::new(), hashes: Mutex::new(HashMap::new()) }
    }

    fn inside(&self, path: &str) -> Option<PathBuf> {
        if path.is_empty() || path.starts_with('/') || path.contains("..") {
            return None;
        }
        let resolved = self.root.join(path);
        let real = resolved.canonicalize().ok()?;
        let root = self.real_root.get_or_init(|| self.root.canonicalize().ok()).as_ref()?;
        real.starts_with(root).then_some(resolved)
    }

    /// The SHA-256 of the manifest and declaration files of a package, each as its relative path and
    /// its bytes, as 0.12.x hashes them; a nested `node_modules` is another package.
    fn hash(&self, directory: &str) -> Option<String> {
        let found = self.inside(directory).filter(|dir| dir.is_dir())?;
        let mut digest = Sha256::new();
        for file in package_files(&found) {
            digest.update(file.strip_prefix(&found).ok()?.to_string_lossy().as_bytes());
            digest.update([0]);
            digest.update(fs::read(&file).inspect_err(|_| log::debug!("event=package-hash-failed")).ok()?);
            digest.update([0]);
        }
        Some(digest.finalize().iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        }))
    }
}

fn package_files(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && name != "node_modules" {
                pending.push(entry.path());
            } else if kind.is_file() && (name == "package.json" || PACKAGE_FILES.iter().any(|end| name.ends_with(end))) {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    found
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

    fn package_hash(&self, directory: &str) -> Option<String> {
        if let Some(known) = self.hashes.lock().unwrap_or_else(PoisonError::into_inner).get(directory) {
            return known.clone();
        }
        let hash = self.hash(directory);
        self.hashes.lock().unwrap_or_else(PoisonError::into_inner).insert(directory.to_owned(), hash.clone());
        hash
    }
}

/// Keeps declaration indexes in files under a directory, named by the hash of their key. An index
/// is written to a temporary file and renamed, so a reader never sees a partial one.
struct DiskDeclarationCache {
    directory: PathBuf,
}

impl DiskDeclarationCache {
    fn file(&self, key: &str) -> PathBuf {
        self.directory.join(format!("{}.bin", sha256(key)))
    }
}

impl DeclarationCache for DiskDeclarationCache {
    fn load(&self, key: &str) -> Option<Vec<u8>> {
        let file = self.file(key);
        file.is_file().then(|| fs::read(file).inspect_err(|_| log::debug!("event=declaration-cache-unreadable")).ok()).flatten()
    }

    fn store(&self, key: &str, bytes: &[u8]) {
        let stored = fs::create_dir_all(&self.directory).and_then(|()| {
            let temporary = self.directory.join(format!("index-{}-{}-{:?}.tmp", sha256(key), std::process::id(), std::thread::current().id()));
            fs::write(&temporary, bytes)?;
            fs::rename(&temporary, self.file(key))
        });
        if stored.is_err() {
            log::warn!("event=declaration-cache-unwritable");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_adapter_answers_for_typescript_and_javascript_with_one_source() {
        assert_eq!(NodeTypeFactsAdapters.languages(), [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]);
        let facts = NodeTypeFactsAdapters.for_project(Path::new("."));
        assert_eq!(facts.iter().map(|(language, _)| *language).collect::<Vec<_>>(), [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]);
    }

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
        let files = ProjectDeclarationFiles::new(root.clone());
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
        let hash = files.package_hash("node_modules/pkg").unwrap();
        assert_eq!(fs::read_dir(root.join(CACHE_DIRECTORY)).unwrap().count(), 1);

        write(&root, "node_modules/pkg/index.d.ts", "export declare function load(id: number): number;\n");
        let changed = ProjectDeclarationFiles::new(root.clone());
        assert_ne!(changed.package_hash("node_modules/pkg").unwrap(), hash);
        let facts = NodeTypeFactsAdapters.for_project(&root)[0].1.facts_of(&unit, std::slice::from_ref(&span), &BTreeSet::from([FactKind::Type]));
        assert_eq!(facts.type_of(&span).map(|ty| ty.display()).as_deref(), Some("number"));
        assert_eq!(fs::read_dir(root.join(CACHE_DIRECTORY)).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }
}
