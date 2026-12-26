//! Gives a rule that follows calls into other files the graphs of the files its unit depends on,
//! directly or through others. Each file is parsed once per run, for its summary and its graphs;
//! a file that does not parse has no graphs.
//!
//! Files are numbered in path order and a set of files is a bit set, so the closure of every file
//! stays small even when most files reach most others.

use super::bits::Bits;
use super::frontend::FrontendSupport;
use super::subtypes;
use std::borrow::Cow;
use super::symbols::flow_edges;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use super::prepared::PreparedRule;
use std::hash::Hash;
use ward_analysis_api::application::{DigestHasher, sha256, sha256_bytes};
use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, DependencyEdge, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencySupport, WorkLimit};
use crate::domain::check::{RelatedFile, RelatedFiles};
use crate::domain::flow::RelatedGraphs;
use crate::domain::flow::taint::{ClosureSites, ComponentShared, DeclarationPostings, FileSet, FileShared, GraphCatalog, FileSurface, ProjectCalls, SitePostings, may_vouch, slim};

/// What one file gives the units that read it: the digest of its read surface for each language
/// of those units, and whether a proof of its graphs reads whole bodies.
pub(super) struct Surface {
    digests: Vec<(AnalysisLanguage, String)>,
    whole: bool,
    /// The digest of what the rules of the file's own language read about it from the whole
    /// project (see `RuleCheck::write_reads`); empty when none reads anything.
    reads: String,
}

impl Surface {
    /// The digest of what a unit of `language` reads; empty when no unit of it reads the file.
    fn digest(&self, language: AnalysisLanguage) -> &str {
        self.digests.iter().find(|(read_by, _)| *read_by == language).map_or("", |(_, digest)| digest.as_str())
    }
}

/// The read surfaces of every file, by number, and of every dependency component, by number and
/// reading language; empty when no taint rule reads other files.
#[derive(Default)]
pub(super) struct ReadKeys {
    surfaces: Vec<Surface>,
    components: Vec<BTreeMap<AnalysisLanguage, String>>,
}

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    /// The number of each file, in path order.
    ids: BTreeMap<String, u32>,
    names: Vec<String>,
    /// The files each file depends on, by number.
    closure: Vec<Bits>,
    /// The files that depend, directly or through others, on each file.
    dependents: Vec<Bits>,
    /// The graphs that other files read, slim for TypeScript and JavaScript (see `kept`).
    graphs: Vec<Vec<ControlFlowGraph>>,
    /// Verify mode: the graphs with all their nodes of each file whose `graphs` are slim.
    #[cfg(any(test, feature = "verify-shared"))]
    full: Vec<Option<Vec<ControlFlowGraph>>>,
    /// The language of each file that is a unit.
    languages: Vec<Option<AnalysisLanguage>>,
    trees: Vec<Option<Arc<RelatedFile>>>,
    /// The digest of the text of each file that is a unit.
    texts: Vec<Option<String>>,
    /// The digest of the file each import of a TypeScript or JavaScript file names; none for a
    /// file of another language or one that imports no file.
    imports: Vec<Option<String>>,
    /// The dependency component of each file that shares one with another file: the files whose
    /// closure with themselves is the same set.
    component: Vec<Option<u32>>,
    /// The files of each component (the closure of any of its files with that file), and its
    /// shared parts, built by the first of its files that is analysed.
    components: Vec<Members>,
    /// What each graph holds that no file changes, read by every file around it.
    catalog: Arc<GraphCatalog>,
    /// The sites that each file names, read by every file that reaches it.
    sites: Arc<SitePostings>,
    /// The methods, subtypes and owners that each file declares, read by every file that reaches it.
    declarations: Arc<DeclarationPostings>,
}

/// The files of a dependency component and its shared parts, built once.
struct Members {
    files: Bits,
    built: OnceLock<Component>,
}

/// The shared parts of a dependency component, and whether its graphs hold a check that a
/// membership may vouch for, whose proof reads graphs outside the component.
struct Component {
    shared: Arc<ComponentShared>,
    vouches: bool,
}

// Building the related graphs and their digests.
impl Related {
    /// Reads the dependencies of `units`; empty when `dependencies` is.
    pub(super) fn build(
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        dependencies: &[DependencySupport],
        limit: &WorkLimit,
    ) -> Self {
        if dependencies.is_empty() {
            return Self::default();
        }
        let parsed = parsed(units, frontends, dependencies, limit);
        let (summaries, mut graphs, mut trees) = (parsed.summaries, parsed.graphs, parsed.trees);
        #[cfg(any(test, feature = "verify-shared"))]
        let mut full = parsed.full;
        let found = flow_edges(units, dependencies, &summaries);
        let names: Vec<String> = units
            .iter()
            .map(|unit| unit.path().to_owned())
            .chain(found.iter().flat_map(|edge| [edge.from.clone(), edge.to.clone()]))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ids: BTreeMap<String, u32> = names.iter().cloned().zip(0_u32..).collect();
        let mut next = vec![Vec::new(); names.len()];
        let mut previous = vec![Vec::new(); names.len()];
        for edge in &found {
            let (from, to) = (ids[&edge.from], ids[&edge.to]);
            next[from as usize].push(to);
            previous[to as usize].push(from);
        }
        let reach = reach_of(&next);
        let declared = declared_of(&names, &ids, units, &summaries);
        let closure: Vec<Bits> = (0..names.len() as u32)
            .map(|file| closure_of(file, &reach, &declared))
            .collect();
        let dependents = reach_of(&previous);
        let (component, components) = components_of(&closure);
        log::debug!(
            "event=related-components components={} files={}",
            components.len(),
            component.iter().filter(|id| id.is_some()).count()
        );
        log::debug!(
            "event=related-retained files={} graphs={} trees={}",
            names.len(),
            graphs.values().map(Vec::len).sum::<usize>(),
            trees.len()
        );
        let language: BTreeMap<&str, AnalysisLanguage> = units.iter().map(|unit| (unit.path(), unit.language())).collect();
        let mut texts: BTreeMap<&str, String> = units.iter().map(|unit| (unit.path(), sha256(unit.text()))).collect();
        let mut imports = imports_of(&found, &language);
        let graphs: Vec<Vec<ControlFlowGraph>> = names.iter().map(|name| graphs.remove(name).unwrap_or_default()).collect();
        super::related_size::log(&graphs, std::iter::empty());
        let catalog = Arc::new(GraphCatalog::of(&graphs.concat()));
        let sites = Arc::new(SitePostings::of(&graphs));
        let declarations = Arc::new(DeclarationPostings::of(&graphs, &catalog));
        Self {
            catalog,
            sites,
            declarations,
            texts: names.iter().map(|name| texts.remove(name.as_str())).collect(),
            imports: names.iter().map(|name| imports.remove(name.as_str())).collect(),
            languages: names.iter().map(|name| language.get(name.as_str()).copied()).collect(),
            graphs,
            #[cfg(any(test, feature = "verify-shared"))]
            full: names.iter().map(|name| full.remove(name)).collect(),
            trees: names.iter().map(|name| trees.remove(name)).collect(),
            ids,
            names,
            closure,
            dependents,
            component,
            components,
        }
    }

    /// Whether no file has graphs.
    pub(super) fn is_empty(&self) -> bool {
        self.graphs.iter().all(Vec::is_empty)
    }

    /// The graphs of every file of `languages` and of the files of other languages that they reach,
    /// such as the Java files a Kotlin file calls, in path order.
    pub(super) fn graphs_in(&self, languages: &[AnalysisLanguage]) -> Vec<ControlFlowGraph> {
        let mut read = Bits::new(self.names.len());
        for (file, language) in (0..).zip(&self.languages) {
            if language.is_some_and(|language| languages.contains(&language)) {
                read.insert(file);
                read.union(&self.closure[file as usize]);
            }
        }
        self.graphs_of(&read.ids())
    }

    /// What the unit at `path` reads from other files, as a digest of their text: empty when it
    /// depends on no file.
    pub(super) fn digest_of(&self, path: &str) -> String {
        let Some(&id) = self.ids.get(path) else { return String::new() };
        if self.texts[id as usize].is_none() || self.closure[id as usize].is_empty() {
            return String::new();
        }
        let closure = self.closure[id as usize].ids();
        self.with_imports(id, &closure, self.text_digest(&closure))
    }

    /// `digest`, for a TypeScript or JavaScript unit also over the file that each import of the
    /// unit and of the files of its `closure` names: the same files with the same texts give
    /// other types when an import comes to name another of them (tsconfig `paths`).
    fn with_imports(&self, id: u32, closure: &[u32], digest: String) -> String {
        if !matches!(self.languages[id as usize], Some(AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)) {
            return digest;
        }
        let mut hasher = DigestHasher::default();
        digest.hash(&mut hasher);
        std::iter::once(&id).chain(closure).for_each(|file| self.imports[*file as usize].hash(&mut hasher));
        hasher.hex()
    }

    /// The digest of the names and texts of `files`.
    fn text_digest(&self, files: &[u32]) -> String {
        let mut hasher = DigestHasher::default();
        for &file in files {
            (&self.names[file as usize], &self.texts[file as usize]).hash(&mut hasher);
        }
        hasher.hex()
    }

    /// The calls of every graph, which decide the methods any unit can reach.
    pub(super) fn calls(&self) -> ProjectCalls {
        ProjectCalls::of(self.graphs.iter().flatten())
    }

    /// How many files there are.
    pub(super) fn len(&self) -> usize {
        self.names.len()
    }
}

// The surface of the graphs a rule reads, and its cache keys.
impl Related {
    /// What the file numbered `file` gives the units that read it, for each language of those
    /// units as the rules of that language read it (see [`FileSurface`]): a rule of another
    /// language may read more of it, such as whole bodies its project summaries do not cover.
    pub(super) fn surface_of(&self, file: usize, calls: &ProjectCalls, rules: &[PreparedRule]) -> Surface {
        let surface = FileSurface::of(&self.graphs[file], calls, sha256_bytes);
        let mut hasher = DigestHasher::default();
        self.names[file].hash(&mut hasher);
        surface.write(&mut hasher);
        let digests = self
            .reader_languages(file)
            .into_iter()
            .map(|language| {
                let mut read = hasher.clone();
                for compiled in rules.iter().filter(|rule| rule.runnable.contains(&language)).filter_map(|rule| rule.rule.as_ref()) {
                    compiled.write_surface(&surface, &mut read);
                }
                (language, read.hex())
            })
            .collect();
        Surface { digests, whole: surface.whole(), reads: self.reads_of(file, &surface, rules) }
    }

    /// What the rules of the language of the file numbered `file` read about it from the whole
    /// project, as a digest; empty when they read nothing.
    fn reads_of(&self, file: usize, surface: &FileSurface<'_>, rules: &[PreparedRule]) -> String {
        let Some(language) = self.languages[file] else { return String::new() };
        let mut hasher = DigestHasher::default();
        let mut wrote = false;
        for compiled in rules.iter().filter(|rule| rule.runnable.contains(&language)).filter_map(|rule| rule.rule.as_ref()) {
            wrote |= compiled.write_reads(surface, &mut hasher);
        }
        if wrote { hasher.hex() } else { String::new() }
    }

    /// The languages of the units that read the file numbered `file`: its own and those of the
    /// files that depend on it, whose rules read its graphs too.
    fn reader_languages(&self, file: usize) -> Vec<AnalysisLanguage> {
        let mut found: Vec<AnalysisLanguage> = self.languages[file].into_iter().collect();
        for reader in self.dependents[file].ids() {
            if let Some(language) = self.languages[reader as usize].filter(|language| !found.contains(language)) {
                found.push(language);
            }
        }
        found
    }

    /// The read keys of the files whose surfaces are `surfaces`, by file number.
    pub(super) fn read_keys(&self, surfaces: Vec<Surface>) -> ReadKeys {
        let components = self
            .components
            .iter()
            .map(|members| {
                let files = members.files.ids();
                let languages: BTreeSet<AnalysisLanguage> = files.iter().flat_map(|file| surfaces[*file as usize].digests.iter().map(|(language, _)| *language)).collect();
                languages
                    .into_iter()
                    .map(|language| {
                        let mut hasher = DigestHasher::default();
                        files.iter().for_each(|file| surfaces[*file as usize].digest(language).hash(&mut hasher));
                        (language, hasher.hex())
                    })
                    .collect()
            })
            .collect();
        ReadKeys { surfaces, components }
    }

    /// What the unit at `path` reads from other files, for the key of its cached outcome: what its
    /// rules read about it from the whole project (the values that callers pass its methods, the
    /// tainted fields it names), and the read surfaces of the files it depends on (a dependency component as one digest of its files),
    /// so an edit that changes no surface, such as a method body whose summaries stay the same,
    /// leaves the key as it was. A TypeScript or JavaScript unit reads the trees and the types of
    /// the files around, and a unit whose proofs read whole bodies reads the files that depend on
    /// them too: they key on the text.
    pub(super) fn read_key(&self, keys: &ReadKeys, path: &str) -> String {
        let key = self.read_key_of_files(keys, path);
        let reads = self.ids.get(path).and_then(|id| keys.surfaces.get(*id as usize)).map_or("", |surface| surface.reads.as_str());
        if reads.is_empty() {
            return key;
        }
        let mut hasher = DigestHasher::default();
        (&key, reads).hash(&mut hasher);
        hasher.hex()
    }

    /// The part of `read_key` that the files the unit depends on give.
    fn read_key_of_files(&self, keys: &ReadKeys, path: &str) -> String {
        let Some(&id) = self.ids.get(path) else { return String::new() };
        let closure = self.closure[id as usize].ids();
        if keys.surfaces.is_empty() {
            return self.digest_of(path);
        }
        let whole = keys.surfaces[id as usize].whole || closure.iter().any(|file| keys.surfaces[*file as usize].whole);
        if whole {
            let mut read = closure.clone();
            read.extend(self.dependents_around(path, &closure));
            read.sort_unstable();
            return self.with_imports(id, &closure, self.text_digest(&read));
        }
        if closure.is_empty() {
            return String::new();
        }
        if matches!(self.languages[id as usize], Some(AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)) {
            return self.digest_of(path);
        }
        let Some(language) = self.languages[id as usize] else { return self.digest_of(path) };
        let mut hasher = DigestHasher::default();
        let mut seen = BTreeSet::new();
        for file in closure {
            match self.component[file as usize] {
                Some(component) if seen.insert(component) => keys.components[component as usize].get(&language).hash(&mut hasher),
                Some(_) => {}
                None => keys.surfaces[file as usize].digest(language).hash(&mut hasher),
            }
        }
        hasher.hex()
    }
}

/// The digest of the file each import of a TypeScript or JavaScript file of `edges` names, by the
/// path of the importing file; `languages` gives the language of each unit.
fn imports_of<'a>(edges: &'a [DependencyEdge], languages: &BTreeMap<&str, AnalysisLanguage>) -> BTreeMap<&'a str, String> {
    let mut named: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for edge in edges {
        if matches!(languages.get(edge.from.as_str()), Some(AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)) {
            named.entry(&edge.from).or_default().insert((&edge.reference.specifier, &edge.to));
        }
    }
    named
        .into_iter()
        .map(|(from, imports)| {
            let mut hasher = DigestHasher::default();
            imports.hash(&mut hasher);
            (from, hasher.hex())
        })
        .collect()
}

// Closures, components and dependents.
impl Related {
    /// The files that the unit at `path` depends on, in path order.
    fn closure_at(&self, path: &str) -> Vec<u32> {
        self.ids.get(path).map_or_else(Vec::new, |id| self.closure[*id as usize].ids())
    }

    /// The files that the unit at `path` depends on and that parsed, whose trees it may read, in
    /// path order.
    pub(super) fn files_of(&self, path: &str) -> RelatedFiles {
        self.closure_at(path)
            .iter()
            .filter_map(|other| self.trees[*other as usize].clone())
            .collect()
    }

    /// The graphs of the files that the unit at `path` depends on, in path order, and the parts
    /// its taint rules share. When the unit's own graphs or theirs have a null check that a
    /// membership may vouch for, also the graphs of the files that depend on them: the proof reads
    /// every place that can write to the collection. A unit of a dependency component whose graphs
    /// are the ones read for it here reads the component's graphs and parts, shared with the
    /// component's other units.
    pub(super) fn of(&self, path: &str, own: &[ControlFlowGraph]) -> (RelatedGraphs, FileShared) {
        let Some(&id) = self.ids.get(path) else {
            return (RelatedGraphs::default(), FileShared::default());
        };
        let own = kept(self.languages[id as usize], Cow::Borrowed(own));
        let (related, shared) = self.around(path, id, &own);
        #[cfg(any(test, feature = "verify-shared"))]
        let shared = self.with_full(shared, path, id, &own);
        (related, shared)
    }

    /// What `of` gives for the file `id`, whose own graphs as others read them are `own`.
    fn around(&self, path: &str, id: u32, own: &[ControlFlowGraph]) -> (RelatedGraphs, FileShared) {
        if let Some((related, shared)) = self.in_component(id, own) {
            let shared = shared.with_catalog(Arc::clone(&self.catalog));
            #[cfg(any(test, feature = "verify-shared"))]
            shared.verify(path, own, &related, &FileShared::default(), &RelatedGraphs::new(self.graphs_of(&self.closure[id as usize].ids())));
            return (related, shared);
        }
        let closure = self.closure[id as usize].ids();
        let mut related = self.graphs_of(&closure);
        let around = may_vouch(own) || may_vouch(&related);
        if around {
            let around = self.dependents_around(path, &closure);
            related.extend(self.graphs_of(&around));
        }
        let related = RelatedGraphs::new(related);
        let shared = FileShared::default().with_catalog(Arc::clone(&self.catalog));
        let shared = if own == self.graphs[id as usize].as_slice() { self.reading_postings(shared, id, &closure, around) } else { shared };
        #[cfg(any(test, feature = "verify-shared"))]
        shared.verify(path, own, &related, &FileShared::default(), &RelatedGraphs::new(related.iter().cloned().collect()));
        (related, shared)
    }

    /// The component's graphs without the unit's own and the parts it shares, when the unit is in a
    /// component, its graphs are the ones read for it, and no membership proof reads further.
    fn in_component(&self, id: u32, own: &[ControlFlowGraph]) -> Option<(RelatedGraphs, FileShared)> {
        let Members { files, built } = &self.components[self.component[id as usize]? as usize];
        if own != self.graphs[id as usize].as_slice() {
            log::debug!("event=related-component-skipped reason=graphs-differ");
            return None;
        }
        let component = built.get_or_init(|| {
            let graphs: Arc<[ControlFlowGraph]> = self.graphs_of(&files.ids()).into();
            log::debug!("event=related-component-built files={} graphs={}", files.ids().len(), graphs.len());
            Component { vouches: may_vouch(&graphs), shared: Arc::new(ComponentShared::new(graphs)) }
        });
        if component.vouches {
            return None;
        }
        let start: usize = files.ids().iter().take_while(|file| **file < id).map(|file| self.graphs[*file as usize].len()).sum();
        let skipped = start..start + own.len();
        Some((RelatedGraphs::around(component.shared.graphs().clone(), skipped), FileShared::within(component.shared.clone())))
    }

    /// `shared` reading the sites and the declarations of the file `id`, the files of its
    /// `closure` and, with `around`, the files that depend on them, from the postings of the
    /// project instead of from their graphs.
    fn reading_postings(&self, shared: FileShared, id: u32, closure: &[u32], around: bool) -> FileShared {
        let mut related = FileSet::default();
        closure.iter().for_each(|file| related.insert(*file));
        if around {
            self.dependents_around(&self.names[id as usize], closure).iter().for_each(|file| related.insert(*file));
        }
        let mut with_own = related.clone();
        with_own.insert(id);
        shared
            .with_sites(ClosureSites::new(Arc::clone(&self.sites), with_own.clone()))
            .with_declarations(&self.declarations, with_own, related)
    }

    /// Verify mode: `shared` with the graphs that `around` reads for the file `id` with all their
    /// nodes, when some of them are slim.
    #[cfg(any(test, feature = "verify-shared"))]
    fn with_full(&self, shared: FileShared, path: &str, id: u32, own: &[ControlFlowGraph]) -> FileShared {
        let mut files = self.closure[id as usize].ids();
        if may_vouch(own) || may_vouch(&self.graphs_of(&files)) {
            let around = self.dependents_around(path, &files);
            files.extend(around);
        }
        if files.iter().all(|file| self.full[*file as usize].is_none()) {
            return shared;
        }
        let full = files
            .iter()
            .flat_map(|file| self.full[*file as usize].as_ref().unwrap_or(&self.graphs[*file as usize]))
            .cloned()
            .collect();
        shared.with_full_related(path, RelatedGraphs::new(full))
    }

    fn graphs_of(&self, files: &[u32]) -> Vec<ControlFlowGraph> {
        files.iter().flat_map(|file| &self.graphs[*file as usize]).cloned().collect()
    }

    /// The files that depend, directly or through others, on the file at `path` or on a file it
    /// depends on, and are neither of those; in path order.
    fn dependents_around(&self, path: &str, closure: &[u32]) -> Vec<u32> {
        let mut around = Bits::new(self.names.len());
        closure.iter().chain(self.ids.get(path)).for_each(|file| {
            around.insert(*file);
        });
        let mut found = Bits::new(self.names.len());
        for file in around.ids() {
            found.union(&self.dependents[file as usize]);
        }
        found.remove_all(&around);
        found.ids()
    }

    /// The names of the files that the unit at `path` depends on, in path order.
    #[cfg(test)]
    fn closure_names(&self, path: &str) -> Vec<String> {
        self.closure_at(path).iter().map(|file| self.names[*file as usize].clone()).collect()
    }
}

/// The component of each file, numbered in order of their first file, for the files whose closure
/// with themselves is also the closure with itself of another file; with the files of each.
fn components_of(closure: &[Bits]) -> (Vec<Option<u32>>, Vec<Members>) {
    let mut by_files: HashMap<Vec<u64>, Vec<u32>> = HashMap::new();
    for (file, reached) in closure.iter().enumerate() {
        let mut files = reached.clone();
        files.insert(file as u32);
        by_files.entry(files.0).or_default().push(file as u32);
    }
    let mut shared: Vec<(Vec<u64>, Vec<u32>)> = by_files.into_iter().filter(|(_, members)| members.len() > 1).collect();
    shared.sort_by_key(|(_, members)| members[0]);
    let mut component = vec![None; closure.len()];
    let mut components = Vec::with_capacity(shared.len());
    for (number, (files, members)) in shared.into_iter().enumerate() {
        for file in members {
            component[file as usize] = Some(number as u32);
        }
        components.push(Members { files: Bits(files), built: OnceLock::new() });
    }
    (component, components)
}

/// The files each file reaches through `next`, directly or through others, and not itself.
fn reach_of(next: &[Vec<u32>]) -> Vec<Bits> {
    (0..next.len() as u32).map(|file| reached(file, next)).collect()
}

fn reached(file: u32, next: &[Vec<u32>]) -> Bits {
    let mut seen = Bits::new(next.len());
    let mut pending: Vec<u32> = next[file as usize].clone();
    while let Some(other) = pending.pop() {
        if other != file && seen.insert(other) {
            pending.extend(&next[other as usize]);
        }
    }
    seen
}

/// The files that extend or implement a type that each file declares, by number.
fn declared_of(
    names: &[String],
    ids: &BTreeMap<String, u32>,
    units: &[SourceUnit],
    summaries: &BTreeMap<String, FileSummary>,
) -> Vec<Vec<u32>> {
    let files = subtypes::index(units);
    names
        .iter()
        .map(|name| {
            let declared = summaries.get(name).into_iter().flat_map(|summary| &summary.declared);
            let found: BTreeSet<u32> = declared
                .filter_map(|symbol| files.get(subtypes::simple(&symbol.name)))
                .flatten()
                .filter_map(|file| ids.get(file).copied())
                .collect();
            found.into_iter().collect()
        })
        .collect()
}

/// The files the file depends on, directly or through others, and the files that implement a type
/// that it or one of them declares, with what those depend on.
fn closure_of(file: u32, reach: &[Bits], declared: &[Vec<u32>]) -> Bits {
    let mut seen = reach[file as usize].clone();
    let mut pending: VecDeque<u32> = seen.ids().into();
    pending.push_back(file);
    while let Some(current) = pending.pop_front() {
        for subtype in &declared[current as usize] {
            if *subtype != file && seen.insert(*subtype) {
                pending.push_back(*subtype);
                for other in reach[*subtype as usize].ids() {
                    if other != file && seen.insert(other) {
                        pending.push_back(other);
                    }
                }
            }
        }
    }
    seen
}

/// The summary, the graphs and, for a language whose trees are read, the file of each unit that
/// parses, from one parse of each.
#[derive(Default)]
struct Parsed {
    summaries: BTreeMap<String, FileSummary>,
    graphs: BTreeMap<String, Vec<ControlFlowGraph>>,
    trees: BTreeMap<String, Arc<RelatedFile>>,
    /// Verify mode: the graphs with all their nodes of the files whose `graphs` are slim.
    #[cfg(any(test, feature = "verify-shared"))]
    full: BTreeMap<String, Vec<ControlFlowGraph>>,
}

/// Whether the rules of `language` read the syntax trees of the files a unit depends on. Only
/// TypeScript and JavaScript do. No tree is kept after its readers: each is parsed again when a
/// check reads it (#1207, #1395).
fn reads_related_trees(language: AnalysisLanguage) -> bool {
    matches!(language, AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)
}

/// The graphs of a file of `language` as the units around it read them: a TypeScript or JavaScript
/// file keeps of its syntax nodes only what they read (#1395).
fn kept(language: Option<AnalysisLanguage>, graphs: Cow<'_, [ControlFlowGraph]>) -> Cow<'_, [ControlFlowGraph]> {
    if language.is_some_and(reads_related_trees) { Cow::Owned(slim(&graphs)) } else { graphs }
}

/// What a file gives the units around it.
struct ParsedFile {
    summary: Option<FileSummary>,
    graphs: Option<Vec<ControlFlowGraph>>,
    #[cfg(any(test, feature = "verify-shared"))]
    full: Option<Vec<ControlFlowGraph>>,
    tree: Option<Arc<RelatedFile>>,
}

/// The files are read on the workers of `limit`, one parse a file.
fn parsed(units: &[SourceUnit], frontends: &[FrontendSupport], dependencies: &[DependencySupport], limit: &WorkLimit) -> Parsed {
    let files = limit.map(units, |unit| parsed_file(unit, frontends, dependencies));
    let mut parsed = Parsed::default();
    for (unit, file) in units.iter().zip(files) {
        let Some(file) = file else { continue };
        let path = || unit.path().to_owned();
        parsed.summaries.extend(file.summary.map(|summary| (path(), summary)));
        parsed.graphs.extend(file.graphs.map(|found| (path(), found)));
        parsed.trees.extend(file.tree.map(|tree| (path(), tree)));
        #[cfg(any(test, feature = "verify-shared"))]
        parsed.full.extend(file.full.map(|found| (path(), found)));
    }
    parsed
}

/// What `unit` gives, or none when no unit reads it or it does not parse.
fn parsed_file(unit: &SourceUnit, frontends: &[FrontendSupport], dependencies: &[DependencySupport]) -> Option<ParsedFile> {
    let support = frontends.iter().find(|f| f.language() == unit.language())?;
    let summarizer = dependencies.iter().find(|d| d.language == unit.language()).map(|d| &d.summarizer);
    let lowering = support.flow();
    if summarizer.is_none() && lowering.is_none() {
        return None;
    }
    let parsed = support.parse(unit).filter(|parsed| parsed.diagnostics.is_empty())?;
    let summary = summarizer.map(|summarizer| summarizer.summarize(unit, &parsed.tree));
    let graphs = lowering.map(|lowering| lowering.lower(unit, &parsed.tree).graphs);
    let read = graphs.is_some() && reads_related_trees(unit.language());
    let tree = read.then(|| Arc::new(RelatedFile::new(unit.clone(), support.shared_frontend())));
    #[cfg(any(test, feature = "verify-shared"))]
    let full = graphs.clone().filter(|_| read);
    let graphs = graphs.map(|found| kept(Some(unit.language()), Cow::Owned(found)).into_owned());
    Some(ParsedFile {
        summary,
        graphs,
        #[cfg(any(test, feature = "verify-shared"))]
        full,
        tree,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, DependencyEdge, Reference, Span, SyntaxNode, Symbol};
    use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend, ParseResult};

    /// Parses every file into one leaf, which is all the lowering of a test needs.
    pub(in crate::application::rule) struct OneLeaf;

    impl LanguageFrontend for OneLeaf {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics: Vec::new() }
        }
    }

    /// Declares one type per file, named like the file.
    pub(in crate::application::rule) struct DeclaresItsFile;

    impl FileSummarizer for DeclaresItsFile {
        fn summarize(&self, unit: &SourceUnit, _: &SyntaxNode) -> FileSummary {
            let name = unit.path().trim_end_matches(".java").to_owned();
            let symbol = Symbol { name, span: span(), kind: String::new(), detail: String::new() };
            FileSummary::declarations(unit.path(), Vec::new(), Vec::new(), vec![symbol])
        }
    }

    /// Reports the edges it was built with.
    pub(in crate::application::rule) struct Edges(pub(in crate::application::rule) Vec<(&'static str, &'static str)>);

    impl DependencyResolver for Edges {
        fn resolve(&self, _: &[FileSummary]) -> Vec<DependencyEdge> {
            let reference = Reference { specifier: "x".to_owned(), span: span(), deferred: false };
            self.0
                .iter()
                .map(|(from, to)| DependencyEdge { from: (*from).to_owned(), to: (*to).to_owned(), reference: reference.clone() })
                .collect()
        }
    }

    fn span() -> Span {
        Span::new(1, 1, 1, 2, 0, 1).expect("span")
    }

    fn build_related(
        files: &[(&str, &str)],
        edges: Vec<(&'static str, &'static str)>,
        flow: Option<Arc<dyn ward_analysis_api::domain::port::ControlFlowLowering>>,
    ) -> Related {
        let units: Vec<SourceUnit> =
            files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit")).collect();
        let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
        let mut leaf = FrontendSupport::new(AnalysisLanguage::Java, frontend);
        if let Some(flow) = flow {
            leaf = leaf.with_flow(flow);
        }
        let dependencies = vec![DependencySupport {
            language: AnalysisLanguage::Java,
            summarizer: Arc::new(DeclaresItsFile),
            resolver: Arc::new(Edges(edges)),
        }];
        Related::build(&units, &[leaf], &dependencies, &WorkLimit::new(2).expect("limit"))
    }

    fn closures(files: &[(&str, &str)], edges: Vec<(&'static str, &'static str)>) -> Related {
        build_related(files, edges, None)
    }

    #[test]
    fn an_implementor_of_a_type_the_unit_can_see_joins_its_closure_with_what_it_reaches() {
        let related = closures(
            &[
                ("Page.java", "class Page {}"),
                ("Renderer.java", "interface Renderer {}"),
                ("Html.java", "class Html implements Renderer<String>, Other {}"),
                ("Deep.java", "class Deep extends Html {}"),
                ("Alone.java", "class Alone {}"),
                ("Helper.java", "class Helper {}"),
            ],
            vec![("Page.java", "Renderer.java"), ("Html.java", "Helper.java")],
        );
        assert_eq!(related.closure_names("Page.java"), ["Deep.java", "Helper.java", "Html.java", "Renderer.java"]);
        assert!(related.closure_names("Alone.java").is_empty());
    }

    #[test]
    fn a_file_is_never_in_its_own_closure_and_qualified_supertypes_are_read_by_their_simple_name() {
        let related = closures(
            &[
                ("Base.java", "class Base extends Object {}"),
                ("Sub.java", "class Sub extends shop.Base {}"),
                ("Bound.java", "class Bound { void m(@RequestBody final Dto dto) {} }"),
                ("Dto.java", "class Dto {}"),
            ],
            vec![("Sub.java", "Base.java")],
        );
        assert_eq!(related.closure_names("Base.java"), ["Sub.java"]);
        assert_eq!(related.closure_names("Dto.java"), ["Bound.java"]);
        assert_eq!(related.closure_names("Sub.java"), ["Base.java"]);
    }

    /// Lowers each file into one graph `<file>#run(0)`; a file whose text says `null` has a null
    /// check that a membership may vouch for.
    struct OneGraph;

    impl ward_analysis_api::domain::port::ControlFlowLowering for OneGraph {
        fn lower(&self, unit: &SourceUnit, _: &SyntaxNode) -> ward_analysis_api::domain::port::ControlFlowResult {
            let name = unit.path().trim_end_matches(".java");
            let mut site = ward_analysis_api::domain::ir::FlowSite {
                kind: ward_analysis_api::domain::ir::FlowSiteKind::Call,
                name: format!("call{name}"),
                qualifier: String::new(),
                receiver_type: None,
                annotations: Vec::new(),
                arguments: Vec::new(),
                span: span(),
            };
            if unit.text().contains("null") {
                site.name = "<null-checked>".to_owned();
            }
            let mut blocks = vec![
                ward_analysis_api::domain::ir::BasicBlock::plain(0, Vec::new(), Vec::new()),
                ward_analysis_api::domain::ir::BasicBlock::plain(1, Vec::new(), Vec::new()),
            ];
            blocks[0].sites = vec![site];
            let graph = ControlFlowGraph::new(format!("{name}#run(0)"), span(), blocks, 0, 1).expect("graph");
            ward_analysis_api::domain::port::ControlFlowResult { graphs: vec![graph], failures: Vec::new() }
        }
    }

    fn lowered(files: &[(&str, &str)], edges: Vec<(&'static str, &'static str)>) -> Related {
        build_related(files, edges, Some(Arc::new(OneGraph)))
    }

    fn own(related: &Related, path: &str) -> Vec<ControlFlowGraph> {
        related.graphs[related.ids[path] as usize].clone()
    }

    #[test]
    fn files_that_depend_on_each_other_read_one_component_and_the_graphs_they_would_read_alone() {
        let related = lowered(&[("A.java", "class A {}"), ("B.java", "class B {}"), ("C.java", "class C {}")], vec![("A.java", "B.java"), ("B.java", "A.java"), ("C.java", "A.java")]);
        for path in ["A.java", "B.java"] {
            let (around, shared) = related.of(path, &own(&related, path));
            assert!(shared.in_component(), "{path} shares the component of A and B");
            let other = if path == "A.java" { "B.java" } else { "A.java" };
            assert_eq!(around.iter().cloned().collect::<Vec<_>>(), own(&related, other));
        }
        let (_, alone) = related.of("C.java", &own(&related, "C.java"));
        assert!(!alone.in_component(), "C reads A and B, but neither reads C");
    }

    #[test]
    fn the_rules_of_a_language_read_the_files_of_other_languages_that_its_files_reach() {
        let mut related = lowered(&[("A.java", "class A {}"), ("B.java", "class B {}"), ("C.java", "class C {}")], vec![("A.java", "B.java")]);
        related.languages[0] = Some(AnalysisLanguage::Kotlin);
        let names = |language| related.graphs_in(&[language]).iter().map(|graph| graph.body().to_owned()).collect::<Vec<_>>();
        assert_eq!(names(AnalysisLanguage::Kotlin), ["A#run(0)", "B#run(0)"]);
        assert_eq!(names(AnalysisLanguage::Java), ["B#run(0)", "C#run(0)"]);
        assert!(names(AnalysisLanguage::Swift).is_empty());
    }

    #[test]
    fn files_that_reach_many_files_read_their_sites_and_declarations_from_the_project_postings() {
        use crate::domain::flow::taint::{TaintEntry, TaintSpec, run_viewed};
        use ward_analysis_api::domain::ir::FlowSiteKind;
        let names: Vec<&'static str> = (0..30).map(|number| &*Box::leak(format!("F{number:02}.java").into_boxed_str())).collect();
        let files: Vec<(&str, &str)> = names.iter().map(|name| (*name, "class X {}")).collect();
        let edges: Vec<(&'static str, &'static str)> = names.windows(2).map(|pair| (pair[0], pair[1])).collect();
        let related = lowered(&files, edges);
        let entry = |name: &str, guarded: Vec<usize>| TaintEntry::new(FlowSiteKind::Call, name, None, None, guarded);
        let spec = TaintSpec::new(vec![entry("callF29", Vec::new())], vec![entry("callF00", vec![0])], Vec::new(), Vec::new());
        for name in &names {
            let own = own(&related, name);
            let (around, shared) = related.of(name, &own);
            assert!(!shared.in_component(), "{name} is in a chain, not in a component");
            let _ = run_viewed(&own, &around, &shared, None, &spec);
            // The check of the shared parts builds the bound types, the reached methods and their facts; the sites,
            // the known and the declared methods of the closure come from the postings, not from its graphs.
            assert_eq!(shared.builds(), 3, "{name}");
        }
    }

    #[test]
    fn a_java_file_keeps_no_syntax_tree_for_the_units_that_depend_on_it() {
        let related = lowered(&[("A.java", "class A {}"), ("B.java", "class B {}")], vec![("A.java", "B.java")]);
        assert!(related.trees.iter().all(Option::is_none), "no rule of Java reads the tree of a related file");
        assert!(related.files_of("A.java").is_empty());
        assert!(!related.is_empty(), "the graphs are still kept");
    }

    #[test]
    fn only_typescript_and_javascript_read_the_trees_of_related_files() {
        assert!(reads_related_trees(AnalysisLanguage::TypeScript) && reads_related_trees(AnalysisLanguage::JavaScript));
        assert!(!reads_related_trees(AnalysisLanguage::Java) && !reads_related_trees(AnalysisLanguage::Kotlin));
    }

    #[test]
    fn a_file_whose_graphs_differ_from_the_ones_read_for_it_reads_its_own_related_graphs() {
        let related = lowered(&[("A.java", "class A {}"), ("B.java", "class B {}")], vec![("A.java", "B.java"), ("B.java", "A.java")]);
        let (around, shared) = related.of("A.java", &own(&related, "B.java"));
        assert!(!shared.in_component());
        assert_eq!(around.iter().cloned().collect::<Vec<_>>(), own(&related, "B.java"));
    }

    #[test]
    fn a_component_with_a_check_a_membership_may_vouch_for_is_not_shared() {
        let related = lowered(
            &[("A.java", "class A {}"), ("B.java", "class B { null }"), ("D.java", "class D {}")],
            vec![("A.java", "B.java"), ("B.java", "A.java"), ("D.java", "B.java")],
        );
        let (around, shared) = related.of("A.java", &own(&related, "A.java"));
        assert!(!shared.in_component(), "the proof reads graphs outside the component");
        let read: Vec<ControlFlowGraph> = around.iter().cloned().collect();
        assert!(read.contains(&own(&related, "B.java")[0]), "the closure of A");
        assert!(read.contains(&own(&related, "D.java")[0]), "and D, which writes to what B checks");
    }

    #[test]
    fn the_shared_layers_take_no_specification() {
        for (file, text) in [("related.rs", include_str!("related.rs")), ("shared.rs", include_str!("../../domain/flow/taint/shared.rs"))] {
            let production = text.split("#[cfg(test)]").next().unwrap_or_default();
            assert!(!production.contains("TaintSpec"), "{file} must build its shared parts without a specification");
        }
    }

    #[test]
    fn a_surface_gives_the_digest_of_each_reading_language_and_none_for_another() {
        let surface = Surface { digests: vec![(AnalysisLanguage::Java, "j".to_owned()), (AnalysisLanguage::Kotlin, "k".to_owned())], reads: String::new(), whole: false };
        assert_eq!(surface.digest(AnalysisLanguage::Java), "j");
        assert_eq!(surface.digest(AnalysisLanguage::Kotlin), "k");
        assert_eq!(surface.digest(AnalysisLanguage::Python), "");
    }

    #[test]
    fn the_readers_of_a_file_are_its_own_language_and_those_of_its_dependents_once_each() {
        let mut dependents = vec![Bits::new(3), Bits::new(3), Bits::new(3)];
        dependents[0].insert(1);
        dependents[0].insert(2);
        let languages = vec![Some(AnalysisLanguage::Java), Some(AnalysisLanguage::Kotlin), Some(AnalysisLanguage::Java)];
        let related = Related { languages, dependents, ..Related::default() };
        assert_eq!(related.reader_languages(0), [AnalysisLanguage::Java, AnalysisLanguage::Kotlin]);
        assert_eq!(related.reader_languages(1), [AnalysisLanguage::Kotlin]);
    }

    #[test]
    fn the_text_digest_covers_the_closure_and_is_empty_without_one() {
        let digest = |helper: &str| closures(&[("Page.java", "class Page {}"), ("Helper.java", helper), ("Alone.java", "class Alone {}")], vec![("Page.java", "Helper.java")]);
        let (base, edited) = (digest("class Helper {}"), digest("class Helper { }"));
        assert_eq!(base.len(), 3);
        assert_eq!(base.digest_of("Alone.java"), "", "a unit that depends on no file");
        assert_eq!(base.digest_of("Missing.java"), "");
        assert!(!base.digest_of("Page.java").is_empty());
        assert_ne!(base.digest_of("Page.java"), edited.digest_of("Page.java"), "an edit of the text of a file it depends on");
        assert_eq!(base.digest_of("Alone.java"), edited.digest_of("Alone.java"));
    }

    /// Lowers `<File>.java` holding `name callee...` into one graph `<File>#name(0)` that calls each
    /// callee with no argument; a callee `null` is a null check that a membership may vouch for.
    struct Words;

    impl ward_analysis_api::domain::port::ControlFlowLowering for Words {
        fn lower(&self, unit: &SourceUnit, _: &SyntaxNode) -> ward_analysis_api::domain::port::ControlFlowResult {
            let mut words = unit.text().split_whitespace();
            let name = words.next().unwrap_or("none");
            let sites = words
                .map(|callee| ward_analysis_api::domain::ir::FlowSite {
                    kind: ward_analysis_api::domain::ir::FlowSiteKind::Call,
                    name: if callee == "null" { "<null-checked>".to_owned() } else { callee.to_owned() },
                    qualifier: String::new(),
                    receiver_type: None,
                    annotations: Vec::new(),
                    arguments: Vec::new(),
                    span: span(),
                })
                .collect();
            let mut blocks = vec![
                ward_analysis_api::domain::ir::BasicBlock::plain(0, Vec::new(), Vec::new()),
                ward_analysis_api::domain::ir::BasicBlock::plain(1, Vec::new(), Vec::new()),
            ];
            blocks[0].sites = sites;
            let graph = ControlFlowGraph::new(format!("{}#{name}(0)", unit.path().trim_end_matches(".java")), span(), blocks, 0, 1).expect("graph");
            ward_analysis_api::domain::port::ControlFlowResult { graphs: vec![graph], failures: Vec::new() }
        }
    }

    /// `A.java`, whose `main` calls `run`, depending on `B.java` holding `b`.
    fn reading(b: &str) -> Related {
        let units: Vec<SourceUnit> = [("A.java", "main run"), ("B.java", b)]
            .iter()
            .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit"))
            .collect();
        let support = vec![FrontendSupport::new(AnalysisLanguage::Java, Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>).with_flow(Arc::new(Words))];
        let dependencies = vec![DependencySupport { language: AnalysisLanguage::Java, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![("A.java", "B.java")])) }];
        Related::build(&units, &support, &dependencies, &WorkLimit::new(2).expect("limit"))
    }

    /// The read key of `A.java` when `B.java` holds `b`, from the surfaces of every file.
    fn key_of_a(b: &str) -> String {
        let related = reading(b);
        let calls = related.calls();
        let surfaces = (0..related.len()).map(|file| related.surface_of(file, &calls, &[])).collect();
        related.read_key(&related.read_keys(surfaces), "A.java")
    }

    /// The surface digest of `B.java` holding `b`, as Java units read it.
    fn surface_of_b(b: &str) -> String {
        let related = reading(b);
        related.surface_of(related.ids["B.java"] as usize, &related.calls(), &[]).digest(AnalysisLanguage::Java).to_owned()
    }

    #[test]
    fn the_calls_of_a_method_another_file_calls_are_part_of_its_surface() {
        assert!(!surface_of_b("run load").is_empty());
        assert_ne!(surface_of_b("run load"), surface_of_b("run save"), "B#run is called by A, so its calls are read");
        assert_eq!(surface_of_b("walk load"), surface_of_b("walk save"), "no file calls B#walk");
    }

    #[test]
    fn the_read_key_follows_the_surface_of_a_dependency_and_not_its_text() {
        let base = key_of_a("run load");
        assert!(!base.is_empty());
        assert_eq!(key_of_a("run   load"), base, "a text edit that keeps the surface");
        assert_ne!(key_of_a("run save"), base, "an edit of the calls of a method A calls");
    }

    #[test]
    fn a_dependency_whose_proofs_read_whole_bodies_keys_the_reader_on_text() {
        assert_ne!(key_of_a("run load null"), key_of_a("run load  null"), "a text edit of a file with a check a membership may vouch for");
    }
}
