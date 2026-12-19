//! The sites that each file of a project names, kept once for the project, so that a file whose
//! related files are all the files it reaches reads which sites those files name from the files it
//! reaches instead of building the index of their sites again (see `SiteIndex`).

use super::catalog::{GraphCatalog, Quick};
use super::shared::{Externals, SiteIndex, SiteNames};
use std::ops::Range;
use std::collections::{BTreeMap, HashMap};
#[cfg(any(test, feature = "verify-shared"))]
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// A set of files, by number.
#[derive(Clone, Debug, Default)]
pub struct FileSet(Vec<u64>);

impl FileSet {
    /// The set that holds the files whose bits are set in `words`, 64 to a word.
    #[must_use]
    pub const fn new(words: Vec<u64>) -> Self {
        Self(words)
    }

    /// Adds `file`.
    pub fn insert(&mut self, file: u32) {
        let word = file as usize / 64;
        if word >= self.0.len() {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1_u64 << (file % 64);
    }

    fn contains(&self, file: u32) -> bool {
        self.0.get(file as usize / 64).is_some_and(|word| word & (1_u64 << (file % 64)) != 0)
    }

    fn meets_words(&self, words: &[u64]) -> bool {
        self.0.iter().zip(words).any(|(own, other)| own & other != 0)
    }
}

/// The files that name one site, as a list when they are few and as a set when they are many.
#[derive(Debug)]
enum Posting {
    Few(Vec<u32>),
    Many(Vec<u64>),
}

impl Posting {
    fn of(files: &[u32], words: usize) -> Self {
        if files.len() <= words {
            return Self::Few(files.to_vec());
        }
        let mut set = FileSet(vec![0; words]);
        files.iter().for_each(|file| set.insert(*file));
        Self::Many(set.0)
    }

    fn meets(&self, files: &FileSet) -> bool {
        match self {
            Self::Few(found) => found.iter().any(|file| files.contains(*file)),
            Self::Many(words) => files.meets_words(words),
        }
    }
}

/// The files that hold a name by site kind and prefix, kept as they are asked for.
type PrefixCache = HashMap<(FlowSiteKind, String), Arc<[u64]>>;

/// The external keys of a method name and the files that declare them.
type NamedParts = (Vec<Arc<str>>, Vec<u32>);

/// The names of the sites of each kind, and the annotations of parameters, with the files that name
/// each.
#[derive(Debug, Default)]
pub struct SitePostings {
    names: BTreeMap<FlowSiteKind, BTreeMap<String, Posting>>,
    annotations: BTreeMap<String, Posting>,
    /// The files that name a site of a kind with a name that starts with a prefix, once asked.
    prefixes: RwLock<PrefixCache>,
    words: usize,
}

impl SitePostings {
    /// The postings of `files`, each file's graphs, by file number.
    #[must_use]
    pub fn of(files: &[Vec<ControlFlowGraph>]) -> Self {
        let mut names: BTreeMap<FlowSiteKind, BTreeMap<String, Vec<u32>>> = BTreeMap::new();
        let mut annotations: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (file, graphs) in files.iter().enumerate() {
            let index = SiteIndex::of(graphs.iter());
            for (kind, found) in index.names() {
                let of_kind = names.entry(*kind).or_default();
                for name in found {
                    match of_kind.get_mut(name) {
                        Some(listed) => listed.push(file as u32),
                        None => {
                            of_kind.insert(name.clone(), vec![file as u32]);
                        }
                    }
                }
            }
            for annotation in index.annotations() {
                annotations.entry(annotation.clone()).or_default().push(file as u32);
            }
        }
        let words = files.len().div_ceil(64);
        let posted = |found: BTreeMap<String, Vec<u32>>| -> BTreeMap<String, Posting> { found.into_iter().map(|(name, files)| (name, Posting::of(&files, words))).collect() };
        Self {
            names: names.into_iter().map(|(kind, found)| (kind, posted(found))).collect(),
            annotations: posted(annotations),
            prefixes: RwLock::default(),
            words,
        }
    }

    fn named_by_prefix(&self, kind: FlowSiteKind, prefix: &str) -> Arc<[u64]> {
        let key = (kind, prefix.to_owned());
        if let Some(found) = self.prefixes.read().ok().and_then(|held| held.get(&key).cloned()) {
            return found;
        }
        let mut set = FileSet(vec![0; self.words]);
        if let Some(of_kind) = self.names.get(&kind) {
            for (_, posting) in of_kind
                .range(prefix.to_owned()..)
                .take_while(|(found, _)| found.starts_with(prefix))
                .filter(|(found, _)| found.len() > prefix.len())
            {
                match posting {
                    Posting::Few(files) => files.iter().for_each(|file| set.insert(*file)),
                    Posting::Many(words) => set.0.iter_mut().zip(words).for_each(|(own, more)| *own |= more),
                }
            }
        }
        let built: Arc<[u64]> = set.0.into();
        if let Ok(mut held) = self.prefixes.write() {
            held.insert(key, Arc::clone(&built));
        }
        built
    }
}

/// The sites of the files of a set, read from the postings of the project.
#[derive(Debug)]
pub struct ClosureSites {
    postings: Arc<SitePostings>,
    files: FileSet,
}

impl ClosureSites {
    /// The sites that the files of `files` name, among the files that `postings` hold.
    #[must_use]
    pub const fn new(postings: Arc<SitePostings>, files: FileSet) -> Self {
        Self { postings, files }
    }

    /// The index of the sites these files name, as `SiteIndex::of` builds it from their graphs.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn materialize(&self) -> SiteIndex {
        let mut names: BTreeMap<FlowSiteKind, BTreeSet<String>> = BTreeMap::new();
        for (kind, found) in &self.postings.names {
            for (name, _) in found.iter().filter(|(_, posting)| posting.meets(&self.files)) {
                names.entry(*kind).or_default().insert(name.clone());
            }
        }
        let annotations: BTreeSet<String> =
            self.postings.annotations.iter().filter(|(_, posting)| posting.meets(&self.files)).map(|(name, _)| name.clone()).collect();
        SiteIndex::from_parts(names, annotations)
    }
}

impl SiteNames for ClosureSites {
    fn has_annotation(&self, annotation: &str) -> bool {
        self.postings.annotations.get(annotation).is_some_and(|posting| posting.meets(&self.files))
    }

    fn has_name(&self, kind: FlowSiteKind, name: &str, prefix: Option<&str>) -> bool {
        match prefix {
            None => self.postings.names.get(&kind).and_then(|found| found.get(name)).is_some_and(|posting| posting.meets(&self.files)),
            Some(prefix) => self.files.meets_words(&self.postings.named_by_prefix(kind, prefix)),
        }
    }
}

/// The files that declare a method key, one entry for each graph that declares it, with the number
/// of the graph among all the graphs of the project.
type Declaring = Vec<(u32, u32)>;

/// The keys of one `name/arity` that some file declares, in key order, and the files that declare
/// any of them.
#[derive(Debug)]
struct Named {
    keys: Vec<Arc<str>>,
    files: Posting,
}

/// What each file of a project declares: its methods by `owner#name/arity`, the subtypes it
/// declares, and the methods (`name/arity`) and owners that it names, kept once for the project so
/// that a file reads what the files it reaches declare without building it again.
#[derive(Debug, Default)]
pub struct DeclarationPostings {
    /// Every graph of the project, in file order.
    graphs: Vec<ControlFlowGraph>,
    methods: HashMap<Arc<str>, Declaring, Quick>,
    by_name: HashMap<Arc<str>, Named, Quick>,
    subtypes: BTreeMap<String, Vec<(String, Posting)>>,
    declared: HashMap<Arc<str>, Posting, Quick>,
    owners: HashMap<Arc<str>, Posting, Quick>,
}

impl DeclarationPostings {
    /// The postings of `files`, each file's graphs, by file number, whose facts `catalog` holds.
    #[must_use]
    pub fn of(files: &[Vec<ControlFlowGraph>], catalog: &GraphCatalog) -> Self {
        let words = files.len().div_ceil(64);
        let mut found = Self::default();
        let mut named: HashMap<Arc<str>, NamedParts, Quick> = HashMap::default();
        let mut subtypes: BTreeMap<String, BTreeMap<String, Vec<u32>>> = BTreeMap::new();
        let mut declared: HashMap<Arc<str>, Vec<u32>, Quick> = HashMap::default();
        let mut owners: HashMap<Arc<str>, Vec<u32>, Quick> = HashMap::default();
        for (file, graphs) in files.iter().enumerate() {
            let file = file as u32;
            for graph in graphs {
                let at = found.graphs.len() as u32;
                found.graphs.push(graph.clone());
                let Some(facts) = catalog.get(graph) else { continue };
                if let Some((key, name_key)) = &facts.external {
                    let declaring = found.methods.entry(Arc::clone(key)).or_default();
                    if declaring.is_empty() {
                        named.entry(Arc::clone(name_key)).or_default().0.push(Arc::clone(key));
                    }
                    declaring.push((file, at));
                    push_once(&mut named.entry(Arc::clone(name_key)).or_default().1, file);
                }
                if let Some((supertype, subtype)) = &facts.subtype {
                    push_once(subtypes.entry(supertype.clone()).or_default().entry(subtype.clone()).or_default(), file);
                }
                if let Some(name_key) = &facts.declared {
                    push_once(declared.entry(Arc::clone(name_key)).or_default(), file);
                }
                for owner in &facts.owners {
                    push_once(owners.entry(Arc::clone(owner)).or_default(), file);
                }
            }
        }
        found.by_name = named
            .into_iter()
            .map(|(name_key, (mut keys, files))| {
                keys.sort_unstable();
                (name_key, Named { keys, files: Posting::of(&files, words) })
            })
            .collect();
        found.subtypes = subtypes
            .into_iter()
            .map(|(supertype, subs)| (supertype, subs.into_iter().map(|(subtype, files)| (subtype, Posting::of(&files, words))).collect()))
            .collect();
        found.declared = declared.into_iter().map(|(key, files)| (key, Posting::of(&files, words))).collect();
        found.owners = owners.into_iter().map(|(key, files)| (key, Posting::of(&files, words))).collect();
        found
    }
}

/// Adds `file` to a list of files that grows in file order.
fn push_once(files: &mut Vec<u32>, file: u32) {
    if files.last() != Some(&file) {
        files.push(file);
    }
}

/// What the files of a set declare, read from the postings of the project.
#[derive(Clone, Debug)]
pub struct ClosureDeclarations {
    postings: Arc<DeclarationPostings>,
    files: FileSet,
}

impl ClosureDeclarations {
    /// What `files` declare, among the files that `postings` hold.
    #[must_use]
    pub const fn new(postings: Arc<DeclarationPostings>, files: FileSet) -> Self {
        Self { postings, files }
    }

    pub(super) fn declares_method(&self, key: &str) -> bool {
        self.postings.methods.get(key).is_some_and(|declaring| declaring.iter().any(|(file, _)| self.files.contains(*file)))
    }

    pub(super) fn declares_name(&self, name_key: &str) -> bool {
        self.postings.declared.get(name_key).is_some_and(|posting| posting.meets(&self.files))
    }

    pub(super) fn declares_owner(&self, owner: &str) -> bool {
        self.postings.owners.get(owner).is_some_and(|posting| posting.meets(&self.files))
    }

    pub(super) fn subtypes_of(&self, supertype: &str) -> Vec<String> {
        self.postings
            .subtypes
            .get(supertype)
            .into_iter()
            .flatten()
            .filter(|(_, posting)| posting.meets(&self.files))
            .map(|(subtype, _)| subtype.clone())
            .collect()
    }

    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn known_snapshot(&self) -> (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>) {
        let methods = self
            .postings
            .methods
            .iter()
            .filter(|(_, declaring)| declaring.iter().any(|(file, _)| self.files.contains(*file)))
            .map(|(key, _)| key.to_string())
            .collect();
        let subtypes = self
            .postings
            .subtypes
            .keys()
            .map(|supertype| (supertype.clone(), self.subtypes_of(supertype).into_iter().collect::<BTreeSet<_>>()))
            .filter(|(_, subs)| !subs.is_empty())
            .collect();
        (methods, subtypes)
    }

    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn declared_snapshot(&self) -> (BTreeSet<String>, BTreeSet<String>) {
        let meeting = |found: &HashMap<Arc<str>, Posting, Quick>| found.iter().filter(|(_, posting)| posting.meets(&self.files)).map(|(key, _)| key.to_string()).collect();
        (meeting(&self.postings.declared), meeting(&self.postings.owners))
    }
}

/// The methods of the files of a set that a call can reach, read from the postings of the project:
/// the graphs of the project are numbered by place, and a method of a file outside the set is none.
#[derive(Debug)]
pub struct ClosureExternals {
    postings: Arc<DeclarationPostings>,
    files: FileSet,
}

impl ClosureExternals {
    /// The methods that `files` declare, among the files that `postings` hold.
    #[must_use]
    pub const fn new(postings: Arc<DeclarationPostings>, files: FileSet) -> Self {
        Self { postings, files }
    }

    /// The graph at a place that `unique` gave.
    pub(super) fn graph_at(&self, at: usize) -> &ControlFlowGraph {
        &self.postings.graphs[at]
    }
}

impl Externals for ClosureExternals {
    fn named(&self, name_key: &str) -> &[Arc<str>] {
        self.postings.by_name.get(name_key).filter(|named| named.files.meets(&self.files)).map_or(&[], |named| named.keys.as_slice())
    }

    fn unique(&self, key: &str, skipped: &Range<usize>) -> Option<usize> {
        debug_assert!(skipped.is_empty(), "a closure skips no graph of its own");
        let mut inside = self.postings.methods.get(key)?.iter().filter(|(file, _)| self.files.contains(*file));
        let first = inside.next()?.1 as usize;
        inside.next().is_none().then_some(first)
    }
}
