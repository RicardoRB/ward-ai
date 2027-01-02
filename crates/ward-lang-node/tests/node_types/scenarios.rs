//! The in-memory projects and queries that the native TypeScript fact tests share, as the Java
//! `TypeProject`, `MemoryFiles` and `TypeScenarios` helpers build them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ParseResult, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::dependency::{NodeProjectLayout, resolve};
use ward_lang_node::domain::scopes::NodeScopes;
use ward_lang_node::domain::types::files::{DeclarationCache, DeclarationFiles};
use ward_lang_node::domain::types::{NativeNodeTypeFacts, Program};

pub const UNIT: &str = "src/app.ts";
pub const LIB: &str = "node_modules/typescript/lib/";
pub const ES5: &str = "interface Math { max(...values: number[]): number; }
declare var Math: Math;
interface Array<T> {
  length: number;
  map<U>(callback: (value: T, index: number) => U): U[];
  [n: number]: T;
}
interface Promise<T> { then<R>(onfulfilled: (value: T) => R): Promise<R>; }
interface String { length: number; toUpperCase(): string; }
interface Number { toFixed(digits?: number): string; }
interface Boolean { valueOf(): boolean; }
interface Function { call(thisArg: any): any; }
";

/// Files kept in memory, listed by directory as a file system lists them; reads and lookups are counted.
#[derive(Default)]
pub struct MemoryFiles {
    files: BTreeMap<String, String>,
    reads: AtomicUsize,
    lookups: AtomicUsize,
}

impl MemoryFiles {
    /// The files of `files`, by path.
    pub fn of(files: BTreeMap<String, String>) -> Self {
        Self { files, ..Self::default() }
    }
}

impl DeclarationFiles for MemoryFiles {
    fn read(&self, path: &str) -> Option<String> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.files.get(path).cloned()
    }

    fn exists(&self, path: &str) -> bool {
        self.lookups.fetch_add(1, Ordering::Relaxed);
        self.files.contains_key(path)
    }

    fn list(&self, directory: &str) -> Vec<String> {
        let prefix = format!("{directory}/");
        let names: BTreeSet<String> = self.files.keys().filter_map(|path| path.strip_prefix(&prefix)).map(|rest| rest.split('/').next().unwrap_or(rest).to_owned()).collect();
        names.into_iter().collect()
    }

    fn package_hash(&self, directory: &str) -> Option<String> {
        let prefix = format!("{directory}/");
        let content: String = self.files.iter().filter(|(path, _)| path.starts_with(&prefix)).map(|(path, text)| format!("{path}{text}")).collect();
        (!content.is_empty()).then(|| sha256(&content))
    }
}

/// A declaration cache kept in memory that counts its hits.
#[derive(Default)]
pub struct MemoryCache {
    entries: Mutex<BTreeMap<String, Vec<u8>>>,
    hits: AtomicUsize,
}

impl DeclarationCache for MemoryCache {
    fn load(&self, key: &str) -> Option<Vec<u8>> {
        let found = self.entries.lock().unwrap().get(key).cloned();
        self.hits.fetch_add(usize::from(found.is_some()), Ordering::Relaxed);
        found
    }

    fn store(&self, key: &str, bytes: &[u8]) {
        self.entries.lock().unwrap().insert(key.to_owned(), bytes.to_vec());
    }
}

/// Parses a unit with the frontend of its language, as the Java ANTLR frontend does.
pub struct NodeFrontend;

impl LanguageFrontend for NodeFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.language() == AnalysisLanguage::JavaScript { JavaScriptFrontend.parse(unit) } else { TypeScriptFrontend.parse(unit) }
    }
}

/// A project of in-memory files with an in-memory declaration cache.
#[derive(Default)]
pub struct TypeProject {
    files: Arc<MemoryFiles>,
    cache: Arc<MemoryCache>,
}

impl TypeProject {
    #[must_use]
    pub fn file(mut self, path: &str, text: &str) -> Self {
        Arc::get_mut(&mut self.files).expect("files are added before the first query").files.insert(path.to_owned(), text.to_owned());
        self
    }

    pub fn text(&self, path: &str) -> String {
        self.files.files[path].clone()
    }

    pub fn reads(&self) -> usize {
        self.files.reads.load(Ordering::Relaxed)
    }

    pub fn lookups(&self) -> usize {
        self.files.lookups.load(Ordering::Relaxed)
    }

    pub fn cache_hits(&self) -> usize {
        self.cache.hits.load(Ordering::Relaxed)
    }

    pub fn cache_entries(&self) -> usize {
        self.cache.entries.lock().unwrap().len()
    }

    pub fn facts(&self) -> NativeNodeTypeFacts {
        self.facts_parsing_with(Arc::new(NodeFrontend))
    }

    /// [`Self::facts`] over files that `frontend` parses.
    pub fn facts_parsing_with(&self, frontend: Arc<dyn LanguageFrontend>) -> NativeNodeTypeFacts {
        let layout = NodeProjectLayout { files: self.files.files.keys().filter(|path| !path.contains("node_modules/")).cloned().collect(), ..NodeProjectLayout::default() };
        let project_files = layout.files.clone();
        let resolver = Box::new(move |from: &str, specifier: &str| resolve(&layout, from, "static", specifier));
        let program = Program::new(Arc::clone(&self.files) as Arc<dyn DeclarationFiles>, Arc::clone(&self.cache) as Arc<dyn DeclarationCache>, Arc::clone(&frontend), &project_files, resolver);
        let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
        NativeNodeTypeFacts::new(program, frontend, Arc::new(NodeScopes::new(none)))
    }

    pub fn answer(&self, path: &str, tokens: &[&str]) -> Arc<UnitTypeFacts> {
        let text = self.text(path);
        let language = if path.ends_with(".js") { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
        let spans: Vec<Span> = tokens.iter().map(|token| span(&text, token)).collect();
        let kinds: BTreeSet<FactKind> = [FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Annotations, FactKind::Overrides, FactKind::Throws, FactKind::Constant, FactKind::Members].into();
        self.facts().facts_of(&SourceUnit::new(path, language, &text).unwrap(), &spans, &kinds)
    }
}

/// The span of the last occurrence of `token` in `text`.
pub fn span(text: &str, token: &str) -> Span {
    let at = text.rfind(token).unwrap_or_else(|| panic!("not in the text: {token}"));
    Span::from_byte_range(text, at..at + token.len()).unwrap()
}

/// The project of `unit` with the TypeScript library.
pub fn project(unit: &str) -> TypeProject {
    TypeProject::default().file(UNIT, unit).file(&format!("{LIB}lib.d.ts"), "/// <reference lib=\"es5\" />\n").file(&format!("{LIB}lib.es5.d.ts"), ES5)
}

/// The type of the last occurrence of `token` in the unit, or `-`.
pub fn type_of(project: &TypeProject, token: &str) -> String {
    let facts = project.answer(UNIT, &[token]);
    facts.type_of(&span(&project.text(UNIT), token)).map_or_else(|| "-".to_owned(), |ty| ty.display())
}
