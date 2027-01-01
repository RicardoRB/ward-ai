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
        let words = files.len().div_ceil(FILES_PER_WORD);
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
    /// The member keys of the functions that nothing owns.
    free: HashMap<Arc<str>, Posting, Quick>,
}

/// The files one word of a posting holds, one bit each.
const FILES_PER_WORD: usize = u64::BITS as usize;

impl DeclarationPostings {
    /// The postings of `files`, each file's graphs, by file number, whose facts `catalog` holds.
    #[must_use]
    pub fn of(files: &[Vec<ControlFlowGraph>], catalog: &GraphCatalog) -> Self {
        let words = files.len().div_ceil(FILES_PER_WORD);
        let mut found = Self::default();
        let mut named: HashMap<Arc<str>, NamedParts, Quick> = HashMap::default();
        let mut subtypes: BTreeMap<String, BTreeMap<String, Vec<u32>>> = BTreeMap::new();
        let mut declared: HashMap<Arc<str>, Vec<u32>, Quick> = HashMap::default();
        let mut owners: HashMap<Arc<str>, Vec<u32>, Quick> = HashMap::default();
        let mut free: HashMap<Arc<str>, Vec<u32>, Quick> = HashMap::default();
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
                for (key, value) in &facts.marks {
                    push_once(subtypes.entry(key.clone()).or_default().entry(value.clone()).or_default(), file);
                }
                facts.declared.iter().for_each(|key| post(&mut declared, key, file));
                facts.owners.iter().for_each(|key| post(&mut owners, key, file));
                facts.free.iter().for_each(|key| post(&mut free, key, file));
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
        [found.declared, found.owners, found.free] = [declared, owners, free].map(|keys| keys.into_iter().map(|(key, files)| (key, Posting::of(&files, words))).collect());
        found
    }
}

/// Adds `file` to a list of files that grows in file order.
fn push_once(files: &mut Vec<u32>, file: u32) {
    if files.last() != Some(&file) {
        files.push(file);
    }
}

/// Adds `file` to the files that declare `key`.
fn post(keys: &mut HashMap<Arc<str>, Vec<u32>, Quick>, key: &Arc<str>, file: u32) {
    push_once(keys.entry(Arc::clone(key)).or_default(), file);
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

    /// Whether a function that nothing owns has the member key `key`.
    pub(super) fn declares_free(&self, key: &str) -> bool {
        self.postings.free.get(key).is_some_and(|posting| posting.meets(&self.files))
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
    pub(super) fn declared_snapshot(&self) -> [BTreeSet<String>; 3] {
        let meeting = |found: &HashMap<Arc<str>, Posting, Quick>| found.iter().filter(|(_, posting)| posting.meets(&self.files)).map(|(key, _)| key.to_string()).collect();
        let mut members: BTreeSet<String> = meeting(&self.postings.free);
        members.extend(self.known_snapshot().0);
        [meeting(&self.postings.declared), meeting(&self.postings.owners), members]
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

#[cfg(test)]
mod tests {
    use super::super::dispatched::{Known, known};
    use super::super::shared::ExternalIndex;
    use super::super::unfollowed::Declared;
    use super::*;
    use ward_analysis_api::domain::ir::{BasicBlock, FlowSite, Span};

    fn site(kind: FlowSiteKind, name: &str, annotations: &[&str]) -> FlowSite {
        FlowSite {
            kind,
            name: name.into(),
            qualifier: Default::default(),
            receiver_type: None,
            annotations: annotations.iter().map(|note| (*note).into()).collect(),
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    fn call(name: &str) -> FlowSite {
        site(FlowSiteKind::Call, name, &[])
    }

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    /// Five files. `Shop#price(1)` is declared by files 1 and 2, `readAll` is named by files 0 and 1 and `readLine` by
    /// files 2 and 4 (each posted as a set), `readOne` by file 3 alone (posted as a list), and `read` by file 0.
    fn project() -> Vec<Vec<ControlFlowGraph>> {
        vec![
            vec![graph("Cart#total(0)", vec![call("price"), call("read"), call("readAll"), site(FlowSiteKind::Parameter, "p", &["@Body"])])],
            vec![graph("Shop#price(1)", vec![call("rate"), call("readAll")]), graph("Shop#rate(1)", vec![call("tax")])],
            vec![graph("Shop#price(1)", vec![call("readLine")]), graph("Impl#ward:super:Port", Vec::new()), graph("Pkg:Util#help(2)", Vec::new())],
            vec![graph("Impl#run(1)", vec![call("readOne")]), graph("Tax#tax(1)", vec![call("rate")])],
            vec![graph("Other#reset(0)", vec![call("readLine"), site(FlowSiteKind::Parameter, "q", &["@Path"])])],
        ]
    }

    fn files_of(mask: u32) -> FileSet {
        let mut files = FileSet::default();
        (0..5).filter(|file| mask & (1 << file) != 0).for_each(|file| files.insert(file));
        files
    }

    fn graphs_of(files: &[Vec<ControlFlowGraph>], mask: u32) -> Vec<ControlFlowGraph> {
        files.iter().enumerate().filter(|(file, _)| mask & (1 << file) != 0).flat_map(|(_, graphs)| graphs.clone()).collect()
    }

    #[test]
    fn a_file_set_meets_only_the_words_that_share_a_file() {
        let mut files = FileSet::default();
        files.insert(70);
        assert!(files.contains(70) && !files.contains(6) && !files.contains(200));
        assert!(files.meets_words(&[0, 1 << 6]));
        assert!(!files.meets_words(&[u64::MAX, 1 << 5]));
        assert!(!files.meets_words(&[]));
        assert!(!FileSet::new(vec![0b101]).meets_words(&[0b010]));
        assert!(FileSet::new(vec![0b101]).meets_words(&[0b100]));
    }

    #[test]
    fn a_site_named_by_one_file_is_posted_as_a_list_and_by_more_as_a_set() {
        assert!(matches!(Posting::of(&[3], 1), Posting::Few(files) if files == [3]));
        assert!(matches!(Posting::of(&[3, 4], 1), Posting::Many(words) if words == [0b11000]));
        assert!(matches!(Posting::of(&[], 1), Posting::Few(files) if files.is_empty()));
        assert!(Posting::of(&[3, 4], 1).meets(&files_of(0b10000)) && !Posting::of(&[3, 4], 1).meets(&files_of(0b00111)));
        assert!(Posting::of(&[3], 1).meets(&files_of(0b01000)) && !Posting::of(&[3], 1).meets(&files_of(0b10111)));
    }

    #[test]
    fn the_sites_read_from_the_postings_are_those_a_file_set_names() {
        let files = project();
        let all: Vec<ControlFlowGraph> = graphs_of(&files, 0b11111);
        let postings = Arc::new(SitePostings::of(&files));
        let names: [(FlowSiteKind, &str, Option<&str>); 12] = [
            (FlowSiteKind::Call, "read", None),
            (FlowSiteKind::Call, "readAll", None),
            (FlowSiteKind::Call, "readLine", None),
            (FlowSiteKind::Call, "readOne", None),
            (FlowSiteKind::Call, "nothing", None),
            (FlowSiteKind::Parameter, "p", None),
            (FlowSiteKind::Call, "", Some("read")),
            (FlowSiteKind::Call, "", Some("readLine")),
            (FlowSiteKind::Call, "", Some("re")),
            (FlowSiteKind::Call, "", Some("rea")),
            (FlowSiteKind::Parameter, "", Some("read")),
            (FlowSiteKind::Call, "", Some("zzz")),
        ];
        for mask in 0..32 {
            let built = SiteIndex::of(graphs_of(&files, mask).iter());
            let closure = ClosureSites::new(Arc::clone(&postings), files_of(mask));
            assert_eq!(closure.materialize(), built, "files {mask:05b}: index");
            for annotation in ["@Body", "@Path", "@Missing"] {
                assert_eq!(closure.has_annotation(annotation), built.has_annotation(annotation), "files {mask:05b}: {annotation}");
            }
            for (kind, name, prefix) in names {
                assert_eq!(closure.has_name(kind, name, prefix), built.has_name(kind, name, prefix), "files {mask:05b}: {kind:?} {name} {prefix:?}");
            }
        }
        let every = ClosureSites::new(Arc::clone(&postings), files_of(0b11111));
        assert_eq!(every.materialize(), SiteIndex::of(all.iter()));
        assert!(every.has_annotation("@Body") && every.has_annotation("@Path") && !every.has_annotation("@Missing"));
        assert!(every.has_name(FlowSiteKind::Call, "readLine", None) && !every.has_name(FlowSiteKind::Call, "nothing", None));
        let last = ClosureSites::new(Arc::clone(&postings), files_of(0b10000));
        assert!(last.has_annotation("@Path") && !last.has_annotation("@Body"));
        assert!(last.has_name(FlowSiteKind::Call, "", Some("read")), "readLine goes on after read");
        assert!(!last.has_name(FlowSiteKind::Call, "", Some("readLine")), "a name that only equals the prefix does not go on");
        let one = ClosureSites::new(postings, files_of(0b01000));
        assert!(one.has_name(FlowSiteKind::Call, "", Some("read")) && !one.has_name(FlowSiteKind::Call, "", Some("readOne")));
    }

    #[test]
    fn the_declarations_read_from_the_postings_are_those_a_file_set_declares() {
        let files = project();
        let flat = graphs_of(&files, 0b11111);
        let catalog = GraphCatalog::of(&flat);
        let postings = Arc::new(DeclarationPostings::of(&files, &catalog));
        for mask in 0..32 {
            let own = graphs_of(&files, mask);
            let closure = ClosureDeclarations::new(Arc::clone(&postings), files_of(mask));
            let built_known = known(own.iter(), Some(&catalog));
            let built_declared = Declared::of(own.iter(), Some(&catalog));
            assert!(Known::Closure(closure.clone()) == built_known, "files {mask:05b}: known snapshot");
            assert!(Declared::Closure(closure.clone()) == built_declared, "files {mask:05b}: declared snapshot");
            for key in ["Shop#price/1", "Shop#rate/1", "Impl#run/1", "Tax#tax/1", "Cart#total/0", "Other#reset/0", "Nope#x/0"] {
                assert_eq!(closure.declares_method(key), built_known.declares(key), "files {mask:05b}: {key}");
            }
            for supertype in ["Port", "Nope"] {
                assert_eq!(closure.subtypes_of(supertype), built_known.subtypes_of(supertype), "files {mask:05b}: {supertype}");
            }
            for name in ["price/1", "rate/1", "run/1", "tax/1", "total/0", "help/2", "nope/0"] {
                assert_eq!(closure.declares_name(name), built_declared.has_method(name), "files {mask:05b}: {name}");
            }
            for owner in ["Shop", "Impl", "Tax", "Cart", "Other", "Pkg:Util", "Util", "Nope"] {
                assert_eq!(closure.declares_owner(owner), built_declared.has_owner(owner), "files {mask:05b}: {owner}");
            }
        }
        let every = ClosureDeclarations::new(Arc::clone(&postings), files_of(0b11111));
        assert!(every.declares_method("Shop#price/1") && !every.declares_method("Nope#x/0"));
        assert!(every.declares_name("run/1") && !every.declares_name("nope/0"));
        assert!(every.declares_owner("Impl") && !every.declares_owner("Nope"));
        assert_eq!(every.subtypes_of("Port"), ["Impl"]);
        assert!(every.subtypes_of("Nope").is_empty());
        let without = ClosureDeclarations::new(postings, files_of(0b11011));
        assert!(without.subtypes_of("Port").is_empty(), "the subtype is declared by file 2 alone");
        assert!(without.known_snapshot().1.is_empty(), "a supertype with no subtype in the set is left out");
        assert!(every.known_snapshot().0.contains("Shop#price/1") && every.known_snapshot().1.contains_key("Port"));
    }

    /// An object of a JS or TS module owns its functions as `module#object`, so an owner can hold a `#`.
    #[test]
    fn an_owner_that_holds_a_hash_is_declared_by_every_form_of_the_declarations() {
        let files = vec![
            vec![graph("src/tls#options#check(1)", Vec::new())],
            vec![graph("help(1)", Vec::new())],
            vec![graph("com.acme.Shop#price(1)", Vec::new())],
        ];
        let catalog = GraphCatalog::of(&graphs_of(&files, 0b111));
        let postings = Arc::new(DeclarationPostings::of(&files, &catalog));
        for mask in 0..8 {
            // the same graphs for the catalog, which finds a graph by its identity
            let own: Vec<ControlFlowGraph> = files.iter().enumerate().filter(|(file, _)| mask & (1 << file) != 0).flat_map(|(_, graphs)| graphs.clone()).collect();
            let parsed = Declared::of(own.iter(), None);
            let through = Declared::of(own.iter(), Some(&catalog));
            let closure = Declared::Closure(ClosureDeclarations::new(Arc::clone(&postings), files_of(mask)));
            assert!(through == parsed && closure == parsed, "files {mask:03b}: {parsed:?} {through:?}");
            for declared in [&parsed, &through, &closure] {
                assert_declares(declared, mask);
            }
        }
    }

    fn assert_declares(declared: &Declared, mask: u32) {
        let (tls, free, shop) = (mask & 1 != 0, mask & 2 != 0, mask & 4 != 0);
        assert_eq!([declared.has_owner("src/tls#options"), declared.has_owner("com.acme.Shop"), declared.has_owner("Shop")], [tls, shop, shop], "files {mask:03b}");
        assert!(!declared.has_owner("src/tls") && !declared.has_owner("src/tls#options#check/1") && !declared.has_owner("com.acme.Shop#price/1"), "files {mask:03b}");
        assert_eq!(
            [declared.has_member("src/tls#options", "check/1"), declared.has_member("", "help/1"), declared.has_member("com.acme.Shop", "price/1")],
            [tls, free, shop],
            "files {mask:03b}"
        );
        assert!(!declared.has_member("", "check/1") && !declared.has_member("Shop", "price/1"), "files {mask:03b}");
        assert_eq!([declared.has_method("check/1"), declared.has_method("help/1"), declared.has_method("price/1")], [tls, free, shop], "files {mask:03b}");
    }

    #[test]
    fn the_methods_read_from_the_postings_are_those_the_external_index_finds() {
        let files = project();
        let flat = graphs_of(&files, 0b11111);
        let catalog = GraphCatalog::of(&flat);
        let postings = Arc::new(DeclarationPostings::of(&files, &catalog));
        let none = 0..0;
        for mask in 0..32 {
            let own = graphs_of(&files, mask);
            let index = ExternalIndex::of(own.iter(), Some(&catalog));
            let closure = ClosureExternals::new(Arc::clone(&postings), files_of(mask));
            for name in ["price/1", "rate/1", "run/1", "tax/1", "total/0", "reset/0", "help/2", "nope/0"] {
                assert_eq!(closure.named(name), index.named(name), "files {mask:05b}: {name}");
            }
            for key in ["Shop#price/1", "Shop#rate/1", "Impl#run/1", "Tax#tax/1", "Cart#total/0", "Other#reset/0", "Nope#x/0"] {
                let body = |at: usize| own[at].body().to_owned();
                let found = closure.unique(key, &none).map(|at| closure.graph_at(at).body().to_owned());
                assert_eq!(found, index.unique(key, &none).map(body), "files {mask:05b}: {key}");
            }
        }
        let every = ClosureExternals::new(Arc::clone(&postings), files_of(0b11111));
        assert_eq!(every.named("price/1"), [Arc::from("Shop#price/1")]);
        assert_eq!(every.unique("Shop#price/1", &none), None, "two files declare it");
        assert_eq!(every.unique("Tax#tax/1", &none).map(|at| every.graph_at(at).body().to_owned()).as_deref(), Some("Tax#tax(1)"));
        assert_eq!(every.unique("Other#reset/0", &none).map(|at| every.graph_at(at).body().to_owned()).as_deref(), Some("Other#reset(0)"));
        let second = ClosureExternals::new(postings, files_of(0b00110));
        assert_eq!(second.unique("Shop#price/1", &none).map(|at| second.graph_at(at).body().to_owned()).as_deref(), None);
        assert!(second.named("run/1").is_empty() && second.unique("Impl#run/1", &none).is_none());
    }
}
