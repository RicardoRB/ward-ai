//! Gives a rule that follows calls into other files the graphs of the files its unit depends on,
//! directly or through others. A file's summary and graphs come from its stored entry (see
//! `file_entry`); a file without one is parsed once, and a file that does not parse has no graphs.
//!
//! Files are numbered in path order and a set of files is a bit set, so the closure of every file
//! stays small even when most files reach most others.

use super::bits::Bits;
use super::file_entry::{Entries, Loaded, Store};
use super::frontend::FrontendSupport;
use super::partition::Partition;
use super::reach::reach_of;
use super::read_keys::imports_of;
pub(super) use super::read_keys::ReadKeys;
use super::subtypes;
use super::symbols::{flow_edges, outside_reads};
use std::collections::{BTreeMap, BTreeSet};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, DependencyEdge, FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{DependencySupport, OutsideReads, WorkLimit};
use crate::domain::check::{RelatedFile, RelatedFiles};
use crate::domain::flow::RelatedGraphs;
#[cfg(any(test, feature = "verify-shared"))]
use crate::domain::flow::taint::Alone;
use crate::domain::flow::taint::{ClosureSites, ComponentShared, DeclarationPostings, FileSet, FileShared, GraphCatalog, ProjectCalls, ProjectShared, SitePostings, may_vouch, slim};

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    /// The number of each file, in path order.
    pub(super) ids: BTreeMap<String, u32>,
    pub(super) names: Vec<String>,
    /// The files each file depends on, by number.
    pub(super) closure: Vec<Bits>,
    /// The files that depend, directly or through others, on each file.
    pub(super) dependents: Vec<Bits>,
    /// The graphs that other files read, slim (see `slim`).
    pub(super) graphs: Vec<Vec<ControlFlowGraph>>,
    /// Verify mode: the graphs with all their nodes of each file.
    #[cfg(any(test, feature = "verify-shared"))]
    full: Vec<Option<Vec<ControlFlowGraph>>>,
    /// The language of each file that is a unit.
    pub(super) languages: Vec<Option<AnalysisLanguage>>,
    pub(super) trees: Vec<Option<Arc<RelatedFile>>>,
    /// The digest of the text of each file that is a unit.
    pub(super) texts: Vec<Option<String>>,
    /// The digest of the file each import of a TypeScript or JavaScript file names; none for a
    /// file of another language or one that imports no file.
    pub(super) imports: Vec<Option<String>>,
    /// What the type facts read of each TypeScript or JavaScript file: the digest of its
    /// declarations, else of its text.
    pub(super) facts: Vec<Option<String>>,
    /// What the type facts read through files that are not units (#1399).
    pub(super) outside: OutsideReads,
    /// The digest of the tree of each file whose tree other units may read.
    pub(super) tree_digests: Vec<Option<String>>,
    /// The dependency component of each file that shares one with another file: the files whose
    /// closure with themselves is the same set.
    pub(super) component: Vec<Option<u32>>,
    /// The files of each component (the closure of any of its files with that file), and its
    /// shared parts, built by the first of its files that is analysed.
    pub(super) components: Vec<Members>,
    /// The group of the language of each file, by number (see `Partition`).
    pub(super) group_of: Vec<usize>,
    /// The languages whose files were read.
    pub(super) read_languages: BTreeSet<AnalysisLanguage>,
    /// What each graph holds that no file changes, read by every file around it.
    catalog: Arc<GraphCatalog>,
    /// The sites that each file names, read by every file that reaches it.
    sites: Arc<SitePostings>,
    /// The methods, subtypes and owners that each file declares, read by every file that reaches it.
    declarations: Arc<DeclarationPostings>,
    /// The paths of the files whose frontend panicked, which have no graphs here.
    pub(super) unparsed: Vec<String>,
    /// How many files were read, parsed and stored.
    work: EntryWork,
    /// The trees of the edited files that were parsed for their entries; the run of their rules reads them.
    pub(super) parsed_trees: BTreeMap<String, SyntaxNode>,
}

/// The most edited files whose trees are held from the preparation to their rules: a tree is large, and a run of many
/// files would hold them all.
const KEPT_TREES: usize = 8;

/// What the entries of a run cost: the files read, those parsed and those stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct EntryWork {
    files: usize,
    parsed: usize,
    stored: usize,
}

/// The files of a dependency component and its shared parts, built once.
pub(super) struct Members {
    pub(super) files: Bits,
    built: OnceLock<Component>,
}

/// The shared parts of a dependency component, and whether its graphs hold a check that a
/// membership may vouch for, whose proof reads graphs outside the component.
struct Component {
    shared: Arc<ComponentShared>,
    vouches: bool,
}

/// The group of each language of the units, and the languages whose files are read.
struct Groups {
    of: BTreeMap<AnalysisLanguage, usize>,
    read: BTreeSet<AnalysisLanguage>,
}

// Building the related graphs and their digests.
impl Related {
    /// Reads the dependencies of `units`; empty when `dependencies` is. With `wanted` files, only
    /// the files of the languages that are read together with theirs are read. The entry of each file is
    /// read from `store`, and a file without one is parsed, on the workers of `limit`. What the
    /// units read outside the units is found for those of `wanted`, else for all; the trees of a few
    /// `wanted` files that are parsed here are held for their rules.
    pub(super) fn build(
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        (dependencies, partition): (&[DependencySupport], &Partition),
        limit: &WorkLimit,
        store: Option<Store>,
        wanted: Option<&BTreeSet<String>>,
    ) -> Self {
        if dependencies.is_empty() {
            return Self::default();
        }
        let entries = Entries::new(frontends, dependencies, store);
        let held = wanted.filter(|files| files.len() <= KEPT_TREES);
        let languages: BTreeSet<AnalysisLanguage> = units.iter().map(SourceUnit::language).collect();
        let around = |files: &BTreeSet<String>| partition.around(units.iter().filter(|unit| files.contains(unit.path())).map(SourceUnit::language));
        let read = wanted.map_or_else(|| languages.clone(), |files| around(files).intersection(&languages).copied().collect());
        log::debug!("event=related-languages read={read:?}");
        let loaded = limit.map(units, |unit| read.contains(&unit.language()).then(|| entries.load(unit, held.is_some_and(|files| files.contains(unit.path())))).flatten());
        let groups = Groups { of: partition.numbers(&languages), read };
        let related = Self::joined(units, dependencies, Parsed::of(units, (frontends, dependencies), loaded), wanted, &groups);
        let EntryWork { files, parsed, stored } = related.work;
        log::debug!("event=flow-entries files={files} parsed={parsed} stored={stored}");
        log::debug!("event=related-unparsed files={}", related.unparsed.len());
        related
    }

    /// The closures, the digests and the postings over what each file gave.
    fn joined(units: &[SourceUnit], dependencies: &[DependencySupport], read: Parsed, wanted: Option<&BTreeSet<String>>, groups: &Groups) -> Self {
        let Parsed { summaries, mut graphs, mut trees, mut tree_digests, subtype_names, unparsed, work, parsed_trees, #[cfg(any(test, feature = "verify-shared"))] mut full } = read;
        let found = flow_edges(units, dependencies, &summaries);
        let outside = outside_reads(units, dependencies, &summaries, wanted);
        let Links { names, ids, next, previous } = Links::of(units, &found);
        let loaded = units.iter().filter(|unit| groups.read.contains(&unit.language()));
        let group_of: BTreeMap<&str, usize> = units.iter().map(|unit| (unit.path(), groups.of[&unit.language()])).collect();
        let group_of: Vec<usize> = names.iter().map(|name| group_of.get(name.as_str()).copied().unwrap_or_default()).collect();
        let declared = declared_of(&names, &ids, &group_of, subtypes::index(loaded.clone(), &subtype_names), &summaries);
        let both: Vec<Vec<u32>> = next.into_iter().zip(declared).map(|(mut files, more)| {
            files.extend(more);
            files
        }).collect();
        let closure = reach_of(&both);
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
        let mut texts: BTreeMap<&str, String> = loaded.map(|unit| (unit.path(), sha256(unit.text()))).collect();
        let mut imports = imports_of(&found, &language);
        let graphs: Vec<Vec<ControlFlowGraph>> = names.iter().map(|name| graphs.remove(name).unwrap_or_default()).collect();
        let facts = names.iter().map(|name| facts_of(language.get(name.as_str()).copied(), summaries.get(name), texts.get(name.as_str()))).collect();
        let catalog = Arc::new(GraphCatalog::of_all(graphs.iter().flatten()));
        let sites = Arc::new(SitePostings::of(&graphs));
        let declarations = Arc::new(DeclarationPostings::of(&graphs, &catalog));
        Self {
            facts,
            outside,
            tree_digests: names.iter().map(|name| tree_digests.remove(name)).collect(),
            catalog,
            sites,
            declarations,
            unparsed,
            work,
            parsed_trees,
            texts: names.iter().map(|name| texts.remove(name.as_str())).collect(),
            imports: names.iter().map(|name| imports.remove(name.as_str())).collect(),
            languages: names.iter().map(|name| language.get(name.as_str()).copied()).collect(),
            group_of,
            read_languages: groups.read.clone(),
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

    /// Verify mode: the graphs of every file of `languages` and of the files of other languages that
    /// they reach, such as the Java files a Kotlin file calls, in path order.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn graphs_in(&self, languages: &[AnalysisLanguage]) -> Vec<ControlFlowGraph> {
        self.graphs_of(&self.files_in(languages))
    }

    /// What the taint rules that read the graphs of `files` share for their project-wide pass.
    pub(super) fn project_shared(&self, files: &[u32]) -> ProjectShared {
        ProjectShared::new(self.graphs_of(files).into(), Arc::clone(&self.catalog))
    }

    /// The files of `languages` and the files that they reach, in path order.
    pub(super) fn files_in(&self, languages: &[AnalysisLanguage]) -> Vec<u32> {
        let mut read = Bits::new(self.names.len());
        for (file, language) in (0..).zip(&self.languages) {
            if language.is_some_and(|language| languages.contains(&language)) {
                read.insert(file);
                read.union(&self.closure[file as usize]);
            }
        }
        read.ids()
    }

    /// Verify mode: the graphs that `graphs_in` gives, with all their nodes.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn full_graphs_in(&self, languages: &[AnalysisLanguage]) -> Vec<ControlFlowGraph> {
        self.files_in(languages).iter().flat_map(|file| self.full[*file as usize].as_ref().unwrap_or(&self.graphs[*file as usize])).cloned().collect()
    }

    /// The calls of the graphs of each group of languages that are read together, by group number:
    /// they decide the methods that a unit of the group can reach.
    pub(super) fn calls(&self) -> BTreeMap<usize, ProjectCalls> {
        let groups: BTreeSet<usize> = self.group_of.iter().copied().collect();
        let graphs_of = |group| self.graphs.iter().zip(&self.group_of).filter(move |(_, own)| **own == group).flat_map(|(graphs, _)| graphs);
        groups.into_iter().map(|group| (group, ProjectCalls::of(graphs_of(group)))).collect()
    }

    /// How many files there are.
    pub(super) fn len(&self) -> usize {
        self.names.len()
    }
}

// Closures, components and dependents.
impl Related {
    /// The files that the unit at `path` depends on, in path order.
    pub(super) fn closure_at(&self, path: &str) -> Vec<u32> {
        self.ids.get(path).map_or_else(Vec::new, |id| self.closure[*id as usize].ids())
    }

    /// The files that the unit at `path` depends on and that parsed, whose trees it may read, in
    /// path order.
    pub(super) fn files_of(&self, path: &str) -> RelatedFiles {
        self.closure_at(path).iter().filter_map(|other| self.trees[*other as usize].clone()).collect()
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
        let slimmed = slim(own);
        let (related, shared) = self.around(path, id, &slimmed);
        // what is read alone takes the file's own graphs with all their nodes, as its rules do
        #[cfg(any(test, feature = "verify-shared"))]
        let shared = self.verified(shared, (path, id), &related, &slimmed, own);
        #[cfg(any(test, feature = "verify-shared"))]
        let shared = self.with_full(shared, (path, id), &slimmed, own);
        (related, shared)
    }

    /// What `of` gives for the file `id`, whose own graphs as others read them are `own`.
    fn around(&self, path: &str, id: u32, own: &[ControlFlowGraph]) -> (RelatedGraphs, FileShared) {
        if let Some((related, shared)) = self.in_component(id, own) {
            return (related, shared.with_catalog(Arc::clone(&self.catalog)));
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

    fn graphs_of(&self, files: &[u32]) -> Vec<ControlFlowGraph> {
        files.iter().flat_map(|file| &self.graphs[*file as usize]).cloned().collect()
    }

    /// The files that depend, directly or through others, on the file at `path` or on a file it
    /// depends on, and are neither of those; in path order.
    pub(super) fn dependents_around(&self, path: &str, closure: &[u32]) -> Vec<u32> {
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

// What verify mode compares the shared parts of a file with.
#[cfg(any(test, feature = "verify-shared"))]
impl Related {
    /// Verify mode: `shared`, whose parts are built from the file's `slimmed` graphs and `related`,
    /// compared with the parts built from its `own` graphs and the graphs read for it alone.
    fn verified(&self, shared: FileShared, (path, id): (&str, u32), related: &RelatedGraphs, slimmed: &[ControlFlowGraph], own: &[ControlFlowGraph]) -> FileShared {
        let alone = if shared.in_component() {
            self.graphs_of(&self.closure[id as usize].ids())
        } else {
            related.iter().cloned().collect()
        };
        shared.verified(path, slimmed, related, Alone::of(own, RelatedGraphs::new(alone)))
    }

    /// Verify mode: `shared` with what is read alone of the graphs that `around` reads for the file
    /// `id` with all their nodes, when some of them are slim.
    fn with_full(&self, shared: FileShared, (path, id): (&str, u32), slimmed: &[ControlFlowGraph], own: &[ControlFlowGraph]) -> FileShared {
        let mut files = self.closure[id as usize].ids();
        if may_vouch(slimmed) || may_vouch(&self.graphs_of(&files)) {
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
        shared.with_full_related(path, Alone::of(own, RelatedGraphs::new(full)))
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

/// The files of the graph, numbered in path order, with the files each depends on and those that
/// depend on it.
struct Links {
    names: Vec<String>,
    ids: BTreeMap<String, u32>,
    next: Vec<Vec<u32>>,
    previous: Vec<Vec<u32>>,
}

impl Links {
    fn of(units: &[SourceUnit], edges: &[DependencyEdge]) -> Self {
        let names: Vec<String> = units
            .iter()
            .map(|unit| unit.path().to_owned())
            .chain(edges.iter().flat_map(|edge| [edge.from.clone(), edge.to.clone()]))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ids: BTreeMap<String, u32> = names.iter().cloned().zip(0_u32..).collect();
        let mut next = vec![Vec::new(); names.len()];
        let mut previous = vec![Vec::new(); names.len()];
        for edge in edges {
            let (from, to) = (ids[&edge.from], ids[&edge.to]);
            next[from as usize].push(to);
            previous[to as usize].push(from);
        }
        Self { names, ids, next, previous }
    }
}

/// The files that extend or implement a type that each file declares, by number; `files` gives
/// those of each type name.
fn declared_of(
    names: &[String],
    ids: &BTreeMap<String, u32>,
    group_of: &[usize],
    files: BTreeMap<String, BTreeSet<String>>,
    summaries: &BTreeMap<String, FileSummary>,
) -> Vec<Vec<u32>> {
    names
        .iter()
        .zip(group_of)
        .map(|(name, group)| {
            let declared = summaries.get(name).into_iter().flat_map(|summary| &summary.declared);
            let found: BTreeSet<u32> = declared
                .filter_map(|symbol| files.get(subtypes::simple(&symbol.name)))
                .flatten()
                .filter_map(|file| ids.get(file).copied())
                .filter(|file| group_of[*file as usize] == *group)
                .collect();
            found.into_iter().collect()
        })
        .collect()
}

/// What the type facts read of a file of `language`: the digest of its declarations that its
/// summary gives, else of its text, which `text` holds; none for a language without type facts of
/// other files.
fn facts_of(language: Option<AnalysisLanguage>, summary: Option<&FileSummary>, text: Option<&String>) -> Option<String> {
    language.filter(|language| reads_related_trees(*language))?;
    summary.map(|summary| &summary.types_digest).filter(|digest| !digest.is_empty()).or(text).cloned()
}

/// What the entries of the units give, by path: the summary, the graphs, for a language whose
/// trees are read the file, and the subtype names.
#[derive(Default)]
struct Parsed {
    summaries: BTreeMap<String, FileSummary>,
    graphs: BTreeMap<String, Vec<ControlFlowGraph>>,
    trees: BTreeMap<String, Arc<RelatedFile>>,
    tree_digests: BTreeMap<String, String>,
    subtype_names: BTreeMap<String, BTreeSet<String>>,
    unparsed: Vec<String>,
    work: EntryWork,
    parsed_trees: BTreeMap<String, SyntaxNode>,
    /// Verify mode: the graphs with all their nodes of each file.
    #[cfg(any(test, feature = "verify-shared"))]
    full: BTreeMap<String, Vec<ControlFlowGraph>>,
}

impl Parsed {
    fn of(units: &[SourceUnit], support: (&[FrontendSupport], &[DependencySupport]), files: Vec<Option<Loaded>>) -> Self {
        let mut parsed = Self::default();
        for (unit, file) in units.iter().zip(files) {
            if let Some(file) = file {
                parsed.add(unit, support, file);
            }
        }
        parsed
    }

    fn add(&mut self, unit: &SourceUnit, (frontends, dependencies): (&[FrontendSupport], &[DependencySupport]), file: Loaded) {
        let path = || unit.path().to_owned();
        self.work.files += 1;
        self.work.parsed += usize::from(file.parsed);
        self.work.stored += usize::from(file.stored);
        if file.panicked {
            self.unparsed.push(path());
        }
        self.parsed_trees.extend(file.tree.map(|tree| (path(), tree)));
        #[cfg(any(test, feature = "verify-shared"))]
        self.full.extend(file.full.map(|found| (path(), found)));
        let Some(entry) = file.entry else { return };
        if entry.graphs.is_some() && reads_related_trees(unit.language()) {
            let frontend = frontends.iter().find(|support| support.language() == unit.language());
            let summarizer = dependencies.iter().find(|support| support.language == unit.language()).map(|support| Arc::clone(&support.summarizer));
            self.trees.extend(frontend.map(|support| {
                let file = RelatedFile::new(unit.clone(), support.shared_frontend());
                (path(), Arc::new(match summarizer { Some(summarizer) => file.declaring(summarizer), None => file }))
            }));
        }
        self.summaries.extend(entry.summary.map(|summary| (path(), summary)));
        self.graphs.extend(entry.graphs.map(|found| (path(), found)));
        self.tree_digests.extend(entry.tree_digest.map(|digest| (path(), digest)));
        self.subtype_names.insert(path(), entry.subtype_names);
    }
}

/// Whether the rules of `language` read the syntax trees of the files a unit depends on. Only
/// TypeScript and JavaScript do. No tree is kept after its readers: each is parsed again when a
/// check reads it (#1207, #1395).
pub(super) fn reads_related_trees(language: AnalysisLanguage) -> bool {
    matches!(language, AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)
}

#[cfg(test)]
pub(super) mod tests {
    use crate::application::rule::read_keys::Surface;
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, DependencyEdge, Reference, Span, SyntaxNode, Symbol};
    use ward_analysis_api::domain::port::{AnalysisCache, DependencyResolver, FileSummarizer, LanguageFrontend, ParseResult};

    /// Parses every file into one leaf, which is all the lowering of a test needs.
    pub(in crate::application::rule) struct OneLeaf;

    impl LanguageFrontend for OneLeaf {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics: Vec::new() }
        }
    }

    /// A cache in memory.
    #[derive(Default)]
    pub(in crate::application::rule) struct Kept(pub(in crate::application::rule) std::sync::Mutex<BTreeMap<String, String>>);

    impl AnalysisCache for Kept {
        fn read(&self, key: &str) -> Option<String> {
            self.0.lock().expect("lock").get(key).cloned()
        }

        fn write(&self, key: &str, value: &str) {
            self.0.lock().expect("lock").insert(key.to_owned(), value.to_owned());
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
        Related::build(&units, &[leaf], (&dependencies, &Partition::default()), &WorkLimit::new(2).expect("limit"), None, None)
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
                name: format!("call{name}").into(),
                qualifier: Default::default(),
                receiver_type: None,
                annotations: Default::default(),
                arguments: Default::default(),
                span: span(),
            };
            if unit.text().contains("null") {
                site.name = "<null-checked>".into();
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
            assert!(run_viewed(&own, &around, &shared, None, &spec, &|_| true).is_empty(), "{name}");
            // The check of the shared parts builds the bound types, the reached methods and their facts; the sites,
            // the known and the declared methods of the closure come from the postings, not from its graphs.
            assert_eq!(shared.builds(), 3, "{name}");
        }
    }

    #[test]
    fn many_rules_over_one_file_read_the_parts_that_verify_mode_built_for_it_once() {
        use crate::domain::flow::taint::{Alone, TaintEntry, TaintSpec, run_viewed};
        use ward_analysis_api::domain::ir::FlowSiteKind;
        let related = lowered(&[("A.java", "A load exec query"), ("B.java", "B load")], vec![("A.java", "B.java")]);
        let own = own(&related, "A.java");
        let (around, shared) = related.of("A.java", &own);
        // no graph here is slim, so the full graphs are given by hand
        let full = Alone::of(&own, RelatedGraphs::new(around.iter().cloned().collect()));
        let shared = shared.with_full_related("A.java", full);
        let entry = |name: &str, guarded: Vec<usize>| TaintEntry::new(FlowSiteKind::Call, name, None, None, guarded);
        let before = shared.alone_work();
        for rule in 0..40 {
            let sink = if rule % 2 == 0 { "callexec" } else { "callquery" };
            let spec = TaintSpec::new(vec![entry("callload", Vec::new())], vec![entry(sink, vec![0])], Vec::new(), Vec::new());
            assert!(run_viewed(&own, &around, &shared, None, &spec, &|_| true).is_empty(), "no loaded value reaches {sink}");
        }
        assert_eq!(before, (6, 6, 0), "the known and declared methods, sites, bound types, reached methods and facts, twice");
        assert_eq!(shared.alone_work(), before, "no rule builds any of them again");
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
        // The project's parts run with the two specifications of no rule, which they do not name.
        let project = include_str!("../../domain/flow/taint/project_shared.rs");
        for (file, text) in [("related.rs", include_str!("related.rs")), ("shared.rs", include_str!("../../domain/flow/taint/shared.rs")), ("project_shared.rs", project)] {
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
    pub(in crate::application::rule) struct Words;

    impl ward_analysis_api::domain::port::ControlFlowLowering for Words {
        fn lower(&self, unit: &SourceUnit, _: &SyntaxNode) -> ward_analysis_api::domain::port::ControlFlowResult {
            let mut words = unit.text().split_whitespace();
            let name = words.next().unwrap_or("none");
            let sites = words
                .map(|callee| ward_analysis_api::domain::ir::FlowSite {
                    kind: ward_analysis_api::domain::ir::FlowSiteKind::Call,
                    name: if callee == "null" { "<null-checked>".into() } else { callee.into() },
                    qualifier: Default::default(),
                    receiver_type: None,
                    annotations: Default::default(),
                    arguments: Default::default(),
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
        Related::build(&units, &support, (&dependencies, &Partition::default()), &WorkLimit::new(2).expect("limit"), None, None)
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
    fn a_dependency_whose_proofs_read_whole_bodies_keys_the_reader_on_all_its_graphs() {
        let base = key_of_a("walk load null");
        assert_eq!(key_of_a("walk   load null"), base, "a text edit that keeps the graphs");
        assert_ne!(key_of_a("walk save null"), base, "a body that no file calls, which the proof reads");
        assert_eq!(key_of_a("walk load"), key_of_a("walk save"), "without such a check that body is not read");
    }
}
