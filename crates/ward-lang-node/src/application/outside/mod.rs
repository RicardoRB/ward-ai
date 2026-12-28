//! What the type facts read through files that are not units (#1399), such as those that
//! `[exclude] paths` leaves out: the facts open every file of the project that an import names, so
//! the key of a unit that reaches one holds the declarations of all it reads from there on.
//!
//! The units are followed by the imports of their summaries. Only a file without one is read, and
//! its summary is kept by its path and text, unless it does not parse.

use crate::domain::dependency::{NodeProjectLayout, NodeResolver, resolve};
use crate::domain::summary::KeyedNodeSummarizer;
use crate::domain::types::files::{DeclarationCache, DeclarationFiles};
use crate::domain::types::{directory_of, is_javascript, relative};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, DependencyEdge, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend, OutsideReads};

const FIELD: char = '\0';
const WALKED: &str = "walked";
const FILE: &str = "file";
const MISSING: &str = "missing";
const UNREADABLE: &str = "-";

/// The project as the type facts see it, which holds more files than the units of a run.
pub trait ProjectSources: Send + Sync {
    /// Every source file under the root, a unit or not.
    fn source_files(&self) -> &BTreeSet<String>;

    /// The layout the facts resolve specifiers with.
    fn layout(&self) -> &NodeProjectLayout;

    /// The files as the facts read them.
    fn files(&self) -> &dyn DeclarationFiles;
}

/// [`NodeResolver`] with what the facts read beyond the units.
pub struct ProjectResolution {
    units: NodeResolver,
    paths: BTreeSet<String>,
    project: Arc<dyn ProjectSources>,
    frontend: Arc<dyn LanguageFrontend>,
    kept: Arc<dyn DeclarationCache>,
    /// Where each specifier leads from a directory.
    located: Mutex<HashMap<(String, String), Option<String>>>,
}

/// What the walk reads of one file.
#[derive(Default)]
struct Node {
    /// The digest of its declarations, else of its text.
    digest: String,
    /// The specifiers that name a file, with the file.
    imports: Vec<(String, String)>,
}

/// The files followed so far and what a later run has to check.
#[derive(Default)]
struct Walk<'a> {
    summaries: HashMap<&'a str, &'a FileSummary>,
    nodes: HashMap<String, Arc<Node>>,
    record: BTreeSet<String>,
}

impl ProjectResolution {
    /// The resolution of the units at `paths`, which `units` links, in `project`; a file that is no
    /// unit is parsed with `frontend` and its summary kept in `kept`.
    #[must_use]
    pub fn new(units: NodeResolver, paths: BTreeSet<String>, project: Arc<dyn ProjectSources>, frontend: Arc<dyn LanguageFrontend>, kept: Arc<dyn DeclarationCache>) -> Self {
        Self { units, paths, project, frontend, kept, located: Mutex::default() }
    }

    /// The file that the facts read for `specifier` written in `from`.
    fn locate(&self, from: &str, specifier: &str) -> Option<String> {
        let key = (directory_of(from).to_owned(), specifier.to_owned());
        let mut located = self.located.lock().unwrap_or_else(PoisonError::into_inner);
        located
            .entry(key)
            .or_insert_with(|| {
                resolve(self.project.layout(), from, "static", specifier).or_else(|| specifier.starts_with('.').then(|| relative(self.project.files(), from, specifier)).flatten())
            })
            .clone()
    }

    fn node(&self, walk: &mut Walk, path: &str) -> Arc<Node> {
        if let Some(known) = walk.nodes.get(path) {
            return Arc::clone(known);
        }
        let (digest, specifiers) = match walk.summaries.get(path) {
            Some(summary) => (self.digest_of(summary), specifiers_of(summary)),
            None => self.outside(walk, path),
        };
        let mut imports = Vec::new();
        for specifier in specifiers {
            match self.locate(path, &specifier) {
                Some(target) => imports.push((specifier, target)),
                None if specifier.starts_with('.') => {
                    walk.record.insert(line(&[MISSING, directory_of(path), &specifier]));
                }
                None => {}
            }
        }
        let node = Arc::new(Node { digest, imports });
        walk.nodes.insert(path.to_owned(), Arc::clone(&node));
        node
    }

    fn digest_of(&self, summary: &FileSummary) -> String {
        if summary.types_digest.is_empty() { self.text_digest(&summary.path) } else { summary.types_digest.clone() }
    }

    fn text_digest(&self, path: &str) -> String {
        self.project.files().read(path).map_or_else(|| UNREADABLE.to_owned(), |text| sha256(&text))
    }

    /// The digest and specifiers of a file without a summary.
    fn outside(&self, walk: &mut Walk, path: &str) -> (String, Vec<String>) {
        let text = self.project.files().read(path);
        let hash = text.as_deref().map_or_else(|| UNREADABLE.to_owned(), sha256);
        walk.record.insert(line(&[FILE, path, &hash]));
        let Some(text) = text else { return (hash, Vec::new()) };
        let key = format!("outside:{}:{path}:{hash}", env!("CARGO_PKG_VERSION"));
        if let Some(kept) = self.kept.load(&key).and_then(|bytes| decode(&bytes)) {
            return kept;
        }
        let language = if is_javascript(path) { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
        let Ok(unit) = SourceUnit::new(path, language, text) else { return (hash, Vec::new()) };
        let parsed = self.frontend.parse(&unit);
        let summary = KeyedNodeSummarizer.summarize(&unit, &parsed.tree);
        let digest = if summary.types_digest.is_empty() { hash } else { summary.types_digest.clone() };
        let found = (digest, specifiers_of(&summary));
        if parsed.diagnostics.is_empty() {
            self.kept.store(&key, &encode(&found));
        }
        found
    }
}

// What a unit reads from the files it reaches, and what a later run checks of it.
impl ProjectResolution {
    /// Everything read from `start` on: each file, its digest and what its specifiers name.
    fn reached(&self, walk: &mut Walk, start: &str) -> BTreeMap<String, Arc<Node>> {
        let mut found = BTreeMap::new();
        let mut pending = vec![start.to_owned()];
        while let Some(path) = pending.pop() {
            if found.contains_key(&path) {
                continue;
            }
            let node = self.node(walk, &path);
            pending.extend(node.imports.iter().map(|(_, target)| target.clone()));
            found.insert(path, node);
        }
        found
    }

    fn digest_from(&self, walk: &mut Walk, start: &str) -> String {
        let read: Vec<String> = self.reached(walk, start).iter().map(|(path, node)| format!("{path}{FIELD}{}{FIELD}{:?}", node.digest, node.imports)).collect();
        sha256(&read.join("\n"))
    }

    /// The units of `wanted` and every unit that they reach through units.
    fn reached_units(&self, walk: &mut Walk, wanted: &BTreeSet<String>) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut pending: Vec<String> = self.paths.intersection(wanted).cloned().collect();
        while let Some(unit) = pending.pop() {
            if found.contains(&unit) {
                continue;
            }
            pending.extend(self.node(walk, &unit).imports.iter().filter(|(_, target)| self.paths.contains(target)).map(|(_, target)| target.clone()));
            found.insert(unit);
        }
        found
    }

    /// For each unit of `units`, which holds every unit that one of them imports, the files without
    /// a summary that it reaches through units.
    fn starts(&self, walk: &mut Walk, units: &BTreeSet<String>) -> BTreeMap<String, BTreeSet<String>> {
        let mut importers: HashMap<String, Vec<String>> = HashMap::new();
        let mut direct: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for unit in units {
            if !walk.summaries.contains_key(unit.as_str()) {
                direct.entry(unit.clone()).or_default().push(unit.clone());
            }
            for (_, target) in &self.node(walk, unit).imports {
                let by = if walk.summaries.contains_key(target.as_str()) { importers.entry(target.clone()).or_default() } else { direct.entry(target.clone()).or_default() };
                by.push(unit.clone());
            }
        }
        let mut starts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (start, mut pending) in direct {
            while let Some(unit) = pending.pop() {
                if starts.entry(unit.clone()).or_default().insert(start.clone()) {
                    pending.extend(importers.get(&unit).into_iter().flatten().cloned());
                }
            }
        }
        starts
    }

    fn walked(&self) -> String {
        let files: Vec<&str> = self.project.source_files().iter().map(String::as_str).collect();
        sha256(&files.join("\n"))
    }

    fn holds(&self, recorded: &str) -> bool {
        let fields: Vec<&str> = recorded.split(FIELD).collect();
        match fields.as_slice() {
            [WALKED, files] => *files == self.walked(),
            [FILE, path, hash] => self.text_digest(path) == *hash,
            [MISSING, from, specifier] => relative(self.project.files(), from, specifier).is_none(),
            _ => false,
        }
    }
}

// The entry points of the two questions of the resolver.
impl ProjectResolution {
    /// What the units of `wanted`, else all units, read outside the units; only the files that
    /// they reach are followed.
    fn read_outside(&self, summaries: &[FileSummary], wanted: Option<&BTreeSet<String>>) -> OutsideReads {
        if wanted.map_or(self.paths.is_empty(), |wanted| self.paths.is_disjoint(wanted)) {
            return OutsideReads::default();
        }
        let mut walk = Walk { summaries: summaries.iter().map(|summary| (summary.path.as_str(), summary)).collect(), ..Walk::default() };
        let reached = wanted.map(|wanted| self.reached_units(&mut walk, wanted));
        let starts = self.starts(&mut walk, reached.as_ref().unwrap_or(&self.paths));
        let asked: Vec<&String> = wanted.unwrap_or(&self.paths).iter().filter(|unit| starts.contains_key(*unit)).collect();
        let digests: BTreeMap<&String, String> =
            asked.iter().flat_map(|unit| &starts[*unit]).collect::<BTreeSet<_>>().into_iter().map(|start| (start, self.digest_from(&mut walk, start))).collect();
        let files: BTreeMap<String, String> = asked
            .into_iter()
            .map(|unit| {
                let read: String = starts[unit].iter().map(|start| digests[start].as_str()).collect();
                (unit.clone(), sha256(&read))
            })
            .collect();
        log::debug!("event=related-outside-reads units={} followed={}", files.len(), walk.nodes.len());
        walk.record.insert(line(&[WALKED, &self.walked()]));
        OutsideReads { files, record: walk.record.into_iter().map(|recorded| format!("{recorded}\n")).collect() }
    }
}

/// The specifiers of the imports of `summary`, which records each as `<kind>:<specifier>`.
fn specifiers_of(summary: &FileSummary) -> Vec<String> {
    summary.imports.iter().filter_map(|reference| reference.specifier.split_once(':').map(|(_, specifier)| specifier.to_owned())).collect()
}

fn line(fields: &[&str]) -> String {
    fields.join(&FIELD.to_string())
}

fn encode((digest, specifiers): &(String, Vec<String>)) -> Vec<u8> {
    let fields: Vec<&str> = std::iter::once(digest).chain(specifiers).map(String::as_str).collect();
    line(&fields).into_bytes()
}

fn decode(bytes: &[u8]) -> Option<(String, Vec<String>)> {
    let mut fields = std::str::from_utf8(bytes).ok()?.split(FIELD).map(str::to_owned);
    Some((fields.next()?, fields.collect()))
}

impl DependencyResolver for ProjectResolution {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        self.units.resolve(summaries)
    }

    fn flow_edges(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        self.units.flow_edges(summaries)
    }

    fn outside_reads(&self, summaries: &[FileSummary]) -> OutsideReads {
        self.read_outside(summaries, None)
    }

    fn outside_reads_of(&self, summaries: &[FileSummary], units: &BTreeSet<String>) -> OutsideReads {
        self.read_outside(summaries, Some(units))
    }

    fn outside_unchanged(&self, record: &str) -> bool {
        record.lines().all(|recorded| self.holds(recorded))
    }

    fn entry_files(&self) -> BTreeSet<String> {
        self.units.entry_files()
    }

    fn module_of(&self, path: &str) -> Option<String> {
        self.units.module_of(path)
    }
}
