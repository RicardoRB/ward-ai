//! The native type facts of TypeScript and JavaScript, opened over the project root as 0.12.x's
//! `NativeNodeTypes` opens them: the project's source files are walked once on the first query,
//! and declarations are read from the root, never from outside it. The declarations of a package
//! file are kept under `.ward/cache/types/node` by the hash of its package.
//!
//! The cache key of a unit holds what the facts read that no import of it shows: the `.d.ts` files
//! of the project and the files they reference, the installed packages and the compiler options of its config.

use super::node_dependencies::layout;
use crate::application::analysis::TypeFactsAdapters;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::application::sha256;
use ward_analysis_api::application::DigestHasher;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::ParseFaults;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::dependency::{NodeProjectLayout, bind_gives_any, index_may_be_undefined, resolve};
use ward_lang_node::domain::scopes::NodeScopes;
use ward_lang_node::domain::types::files::{DeclarationCache, DeclarationFiles};
use ward_lang_node::domain::types::{NativeNodeTypeFacts, Program, path_references};
use ward_lang_node::infrastructure::builtins::NodeBuiltins;

const CACHE_DIRECTORY: &str = ".ward/cache/types/node";
const PACKAGE_FILES: [&str; 3] = [".d.ts", ".d.mts", ".d.cts"];
const NODE_MODULES: &str = "node_modules";
const MANIFEST: &str = "package.json";
/// What npm, pnpm, yarn 1 and later yarn write in a `node_modules` when they install, nested
/// packages included.
const INSTALL_RECORDS: [&str; 4] = [".package-lock.json", ".pnpm/lock.yaml", ".yarn-integrity", ".yarn-state.yml"];
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const SKIPPED_DIRECTORIES: [&str; 9] = ["node_modules", ".git", ".ward", "dist", "build", "out", "coverage", "target", ".next"];
const EXTENSIONS: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// The TypeScript and JavaScript facts of a project, one source for both languages.
#[derive(Default)]
pub struct NodeTypeFactsAdapters {
    faults: ParseFaults,
}

impl NodeTypeFactsAdapters {
    #[must_use]
    pub const fn new(faults: ParseFaults) -> Self {
        Self { faults }
    }
}

impl TypeFactsAdapters for NodeTypeFactsAdapters {
    /// The `.d.ts` files it reads are sources: an edit of one checks that file.
    fn configuration_files(&self) -> &'static [&'static str] {
        &["package.json", "tsconfig.json", "tsconfig.*.json"]
    }

    fn languages(&self) -> &'static [AnalysisLanguage] {
        &[AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]
    }

    fn for_project(&self, root: &Path) -> Vec<(AnalysisLanguage, Arc<dyn TypeFacts>)> {
        let facts: Arc<dyn TypeFacts> = Arc::new(NodeTypes { root: absolute(root), project: OnceLock::new(), installed: OnceLock::new(), facts: OnceLock::new(), faults: self.faults.clone() });
        vec![(AnalysisLanguage::TypeScript, Arc::clone(&facts)), (AnalysisLanguage::JavaScript, facts)]
    }
}

fn absolute(root: &Path) -> PathBuf {
    std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Opens the project on the first query, as 0.12.x does.
struct NodeTypes {
    root: PathBuf,
    /// What the root holds, read once for the facts and the digest.
    project: OnceLock<NodeProject>,
    /// The digest of the declarations that every unit may read.
    installed: OnceLock<String>,
    faults: ParseFaults,
    facts: OnceLock<NativeNodeTypeFacts>,
}

impl NodeTypes {
    fn project(&self) -> &NodeProject {
        self.project.get_or_init(|| NodeProject::read(&self.root))
    }

    fn opened(&self) -> &NativeNodeTypeFacts {
        self.facts.get_or_init(|| open(&self.root, self.project(), &self.faults))
    }
}

impl TypeFacts for NodeTypes {
    fn facts_in(&self, unit: &SourceUnit, tree: Option<&SyntaxNode>, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        self.opened().facts_in(unit, tree, spans, kinds)
    }

    /// The project's `.d.ts` files and installed packages, and the compiler options of the unit. No
    /// source is parsed. A package that another keeps in its own `node_modules` is seen through the
    /// record that the package manager writes at install. A package edited by hand without a new
    /// version in its `package.json` stays unseen, and so does a nested one where no such record is
    /// written: reading the files of every installed package would cost every run. A package that a
    /// link puts there from the project's own folders changes without a version, so its
    /// declarations are read.
    fn unit_digest(&self, unit: &SourceUnit) -> String {
        if !matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript) {
            return String::new();
        }
        let project = self.project();
        let installed = self.installed.get_or_init(|| declarations_digest(&self.root, project));
        let options = (index_may_be_undefined(&project.layout, unit.path()), bind_gives_any(&project.layout, unit.path()));
        format!("{installed}:{}:{}", options.0, options.1)
    }
}

/// The layout of the sources under a root, and the `node_modules` directories beside them.
struct NodeProject {
    layout: Arc<NodeProjectLayout>,
    modules: BTreeSet<String>,
}

impl NodeProject {
    fn read(root: &Path) -> Self {
        let (files, mut modules) = project_files(root);
        log::debug!("event=native-node-types-walked files={} modules={}", files.len(), modules.len());
        let layout = layout(root, files);
        modules.extend(layout.packages.iter().filter(|package| !package.directory.is_empty()).map(|package| format!("{}/{NODE_MODULES}", package.directory)));
        Self { layout: Arc::new(layout), modules }
    }
}

/// The digest of the path and text of each `.d.ts` of the project, of each installed package and
/// of each install record.
fn declarations_digest(root: &Path, project: &NodeProject) -> String {
    let files = ProjectDeclarationFiles::new(root.to_path_buf());
    let mut digest = DigestHasher::default();
    global_declarations(&files, &project.layout.files).hash(&mut digest);
    for record in project.modules.iter().flat_map(|modules| INSTALL_RECORDS.map(|name| format!("{modules}/{name}"))) {
        (&record, files.bytes(&record)).hash(&mut digest);
    }
    for package in project.modules.iter().flat_map(|modules| packages_in(&files, modules)) {
        let linked = files.is_linked_source(&package).then(|| files.package_hash(&package));
        (&package, files.read(&format!("{package}/{MANIFEST}")), linked).hash(&mut digest);
    }
    digest.hex()
}

/// The path and text of each `.d.ts` of the project and of each file that a reference of one
/// names, directly or through others: the files whose globals every unit sees.
fn global_declarations(files: &ProjectDeclarationFiles, sources: &BTreeSet<String>) -> BTreeMap<String, Option<String>> {
    let mut pending: Vec<String> = sources.iter().filter(|path| path.ends_with(".d.ts")).cloned().collect();
    let mut read = BTreeMap::new();
    while let Some(path) = pending.pop() {
        if read.contains_key(&path) {
            continue;
        }
        let text = files.read(&path);
        pending.extend(text.iter().flat_map(|text| path_references(&path, text)));
        read.insert(path, text);
    }
    read
}

/// The directory of each package of the `node_modules` directory `modules`, those of a scope one
/// by one; hidden entries are the tools' own.
fn packages_in(files: &ProjectDeclarationFiles, modules: &str) -> Vec<String> {
    let entries = |directory: &str| {
        let names = files.list(directory).into_iter().filter(|name| !name.starts_with('.'));
        names.map(|name| format!("{directory}/{name}")).collect::<Vec<_>>()
    };
    let scoped = |entry: String| if entry[modules.len() + 1..].starts_with('@') { entries(&entry) } else { vec![entry] };
    entries(modules).into_iter().flat_map(scoped).collect()
}

fn open(root: &Path, project: &NodeProject, faults: &ParseFaults) -> NativeNodeTypeFacts {
    let layout = Arc::clone(&project.layout);
    log::debug!("event=native-node-types-opened files={}", layout.files.len());
    let options = Arc::clone(&layout);
    let bound = Arc::clone(&layout);
    let project_files = layout.files.clone();
    let frontend = faults.guard(Arc::new(NodeFrontend));
    let resolver = Box::new(move |from: &str, specifier: &str| resolve(&layout, from, "static", specifier));
    let files = Arc::new(ProjectDeclarationFiles::new(root.to_path_buf()));
    let cache = Arc::new(UntilAFault { cache: DiskDeclarationCache::under(root), seen: faults.seen(), faults: faults.clone() });
    let program = Program::new(files, cache, Arc::clone(&frontend), &project_files, resolver);
    let scopes = Arc::new(NodeScopes::new(Arc::new(NodeBuiltins::typescript())));
    NativeNodeTypeFacts::new(program, frontend, scopes)
        .with_index_option(Box::new(move |path| index_may_be_undefined(&options, path)))
        .with_bind_option(Box::new(move |path| bind_gives_any(&bound, path)))
}

/// Keeps declarations until a parse panics: the program keeps what it read of a file whatever the
/// parse said, under a key that says nothing of it.
struct UntilAFault {
    cache: DiskDeclarationCache,
    seen: usize,
    faults: ParseFaults,
}

impl DeclarationCache for UntilAFault {
    fn load(&self, key: &str) -> Option<Vec<u8>> {
        self.cache.load(key)
    }

    fn store(&self, key: &str, bytes: &[u8]) {
        if self.faults.seen() == self.seen {
            self.cache.store(key, bytes);
        }
    }
}

/// Parses a file with the frontend of its language, as 0.12.x's shared frontend does.
pub(super) struct NodeFrontend;

impl LanguageFrontend for NodeFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.language() == AnalysisLanguage::JavaScript { JavaScriptFrontend.parse(unit) } else { TypeScriptFrontend.parse(unit) }
    }
}

/// The TypeScript and JavaScript files under `root`, skipping dependencies, outputs and hidden
/// folders, and the `node_modules` directories (or links) in the folders walked.
pub(super) fn project_files(root: &Path) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut found = BTreeSet::new();
    let mut modules = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            log::warn!("event=native-node-types-walk-failed");
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name == NODE_MODULES && !kind.is_file() {
                modules.extend(below(root, &entry.path()));
            } else if kind.is_dir() && !SKIPPED_DIRECTORIES.contains(&name.as_str()) && !name.starts_with('.') {
                pending.push(entry.path());
            } else if kind.is_file() && EXTENSIONS.iter().any(|extension| name.ends_with(extension)) {
                found.extend(below(root, &entry.path()));
            }
        }
    }
    (found, modules)
}

/// `path` relative to `root`, with `/` separators.
fn below(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root).ok().map(|relative| relative.to_string_lossy().replace('\\', "/"))
}

/// The files of a project as the type resolver reads them. A path that leaves the root, by `..` or
/// by a link, is not readable.
pub(super) struct ProjectDeclarationFiles {
    root: PathBuf,
    /// The root with its links resolved, read once: every lookup compares against it.
    real_root: OnceLock<Option<PathBuf>>,
    hashes: Mutex<HashMap<String, Option<String>>>,
}

impl ProjectDeclarationFiles {
    pub(super) fn new(root: PathBuf) -> Self {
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

    /// The bytes of the file at `path`, whatever their size or encoding.
    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        let file = self.inside(path).filter(|file| file.is_file())?;
        fs::read(file).inspect_err(|_| log::debug!("event=install-record-unreadable")).ok()
    }

    /// Whether `directory` is a link to a folder of the project that is not under a
    /// `node_modules`, as a workspace package is linked in.
    fn is_linked_source(&self, directory: &str) -> bool {
        let entry = self.root.join(directory);
        if !fs::symlink_metadata(&entry).is_ok_and(|metadata| metadata.is_symlink()) {
            return false;
        }
        let root = self.real_root.get_or_init(|| self.root.canonicalize().ok()).as_ref();
        let real = entry.canonicalize().ok();
        root.zip(real).is_some_and(|(root, real)| real.strip_prefix(root).is_ok_and(|inner| inner.components().all(|part| part.as_os_str() != NODE_MODULES)))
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
pub(super) struct DiskDeclarationCache {
    directory: PathBuf,
}

impl DiskDeclarationCache {
    /// The cache under the project at `root`.
    pub(super) fn under(root: &Path) -> Self {
        Self { directory: root.join(CACHE_DIRECTORY) }
    }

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
        assert_eq!(NodeTypeFactsAdapters::default().languages(), [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]);
        let facts = NodeTypeFactsAdapters::default().for_project(Path::new("."));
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
        assert_eq!(project_files(&root), (BTreeSet::from(["src/app.ts".to_owned()]), BTreeSet::from(["node_modules".to_owned()])));
        let files = ProjectDeclarationFiles::new(root.clone());
        assert!(files.read("../outside.d.ts").is_none() && !files.exists("/etc/hosts"));
        assert_eq!(files.list("node_modules/pkg"), ["index.d.ts", "package.json"]);

        let text = fs::read_to_string(root.join("src/app.ts")).unwrap();
        let unit = SourceUnit::new("src/app.ts", AnalysisLanguage::TypeScript, &text).unwrap();
        let at = text.rfind("load(1)").unwrap();
        let span = Span::from_byte_range(&text, at..at + "load(1)".len()).unwrap();
        let adapters = NodeTypeFactsAdapters::default().for_project(&root);
        assert_eq!(adapters.iter().map(|(language, _)| *language).collect::<Vec<_>>(), [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]);
        let facts = adapters[0].1.facts_of(&unit, std::slice::from_ref(&span), &BTreeSet::from([FactKind::Type]));
        assert_eq!(facts.type_of(&span).map(|ty| ty.display()).as_deref(), Some("string"));
        let kinds = BTreeSet::from([FactKind::Type]);
        let given = |tree: &SyntaxNode| adapters[0].1.facts_in(&unit, Some(tree), std::slice::from_ref(&span), &kinds).type_of(&span).map(|ty| ty.display());
        assert_eq!(given(&TypeScriptFrontend.parse(&unit).tree).as_deref(), Some("string"));
        assert_eq!(given(&SyntaxNode::leaf("program", Span::NOWHERE)), None, "the adapter reads the tree it is given");
        let hash = files.package_hash("node_modules/pkg").unwrap();
        assert_eq!(fs::read_dir(root.join(CACHE_DIRECTORY)).unwrap().count(), 1);

        write(&root, "node_modules/pkg/index.d.ts", "export declare function load(id: number): number;\n");
        let changed = ProjectDeclarationFiles::new(root.clone());
        assert_ne!(changed.package_hash("node_modules/pkg").unwrap(), hash);
        let facts = NodeTypeFactsAdapters::default().for_project(&root)[0].1.facts_of(&unit, std::slice::from_ref(&span), &BTreeSet::from([FactKind::Type]));
        assert_eq!(facts.type_of(&span).map(|ty| ty.display()).as_deref(), Some("number"));
        assert_eq!(fs::read_dir(root.join(CACHE_DIRECTORY)).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    fn unit_digest_of(root: &Path, path: &str, language: AnalysisLanguage) -> String {
        let unit = SourceUnit::new(path, language, "").unwrap();
        NodeTypeFactsAdapters::default().for_project(root)[0].1.unit_digest(&unit)
    }

    #[cfg(unix)]
    #[test]
    fn the_unit_digest_follows_what_is_installed_linked_and_configured() {
        let root = std::env::temp_dir().join(format!("ward-node-digest-{}", std::process::id()));
        write(&root, "src/app.ts", "");
        write(&root, "packages/ui/package.json", "{\"name\": \"ui\"}");
        write(&root, "packages/ui/index.d.ts", "export declare const a: string;\n");
        write(&root, "node_modules/@s/dep/package.json", "{\"version\": \"1.0.0\"}");
        write(&root, "node_modules/.pnpm/kept/package.json", "{\"version\": \"1.0.0\"}");
        std::os::unix::fs::symlink("../packages/ui", root.join("node_modules/ui")).unwrap();
        std::os::unix::fs::symlink(".pnpm/kept", root.join("node_modules/kept")).unwrap();
        let digest = || unit_digest_of(&root, "src/app.ts", AnalysisLanguage::TypeScript);
        let mut seen = vec![digest()];
        assert_eq!(digest(), seen[0], "nothing changed");
        assert_eq!(unit_digest_of(&root, "a.py", AnalysisLanguage::Python), "");
        for (path, text) in [
            ("node_modules/@s/dep/package.json", "{\"version\": \"1.0.1\"}"),
            ("node_modules/.pnpm/kept/package.json", "{\"version\": \"1.0.1\"}"),
            ("packages/ui/index.d.ts", "export declare const a: number;\n"),
            ("node_modules/.package-lock.json", "{\"packages\": {\"node_modules/kept/node_modules/inner\": {\"version\": \"2.0.0\"}}}"),
            ("node_modules/.pnpm/lock.yaml", "packages:\n  inner@2.0.0: {}\n"),
            ("src/globals.d.ts", "declare const b: string;\n"),
            ("tsconfig.json", "{\"compilerOptions\": {\"noUncheckedIndexedAccess\": true}}"),
            ("tsconfig.json", "{\"compilerOptions\": {\"noUncheckedIndexedAccess\": true, \"strictBindCallApply\": false}}"),
        ] {
            write(&root, path, text);
            let now = digest();
            assert!(!seen.contains(&now), "{path}");
            seen.push(now);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
