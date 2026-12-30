//! Whose object an attribute of a Python file is stored on. Every attribute asks, so the lookups are
//! built once for the run and each question costs a few hash lookups.

use super::exceptions::{EXCEPTION_BASES, Exceptions};
use super::reads::{Hierarchy, Reads, reached};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::FileSummary;

pub(super) const PYTHON_SUFFIX: &str = ".py";
// What the Python summary says about the object an attribute is stored on, when it is not the
// code's own: nobody can name it, or an instance of a type, a name of the file, or an imported
// name. A leading dot marks a relative import.
const UNKNOWN_OWNER: &str = "foreign";
pub(super) const OWNER: &str = "owner:";
pub(super) const REFERENCE: &str = "ref:";
pub(super) const IMPORT: &str = "import:";
// A class of a file with its bases, and a top-level name with the type of what it holds: entries
// among the used names of a Python summary.
const CLASS_ENTRY: &str = "class:";
const INSTANCE_ENTRY: &str = "instance:";
const PACKAGE_FILE: &str = "__init__";
// The bases that read no attribute of the class that derives from them. The builtin value types
// look up only dunder hooks and their own methods on a subclass.
const PLAIN_BASES: [&str; 28] = [
    "object",
    "ABC",
    "abc.ABC",
    "Protocol",
    "typing.Protocol",
    "typing_extensions.Protocol",
    "Generic",
    "typing.Generic",
    "typing_extensions.Generic",
    "enum.Enum",
    "enum.IntEnum",
    "enum.StrEnum",
    "enum.Flag",
    "enum.IntFlag",
    "enum.ReprEnum",
    "Enum",
    "IntEnum",
    "str",
    "int",
    "float",
    "complex",
    "bytes",
    "bytearray",
    "tuple",
    "list",
    "dict",
    "set",
    "frozenset",
];

/// What the project declares that can own an attribute.
pub(super) struct Owners<'a> {
    /// The top-level names of the modules and packages that the project's own Python files make.
    packages: HashSet<&'a str>,
    /// Every contiguous run of the parts of a Python path, since the source root can be any folder.
    modules: HashSet<&'a str>,
    /// The names of the classes of the project.
    pub(super) classes: HashSet<&'a str>,
    /// The classes that derive from no class outside the project that could read their attributes.
    own_classes: HashSet<&'a str>,
    pub(super) exceptions: Exceptions<'a>,
    /// For a module (any trailing run of a path, or none) and a top-level name: where in
    /// `instances` stand the instances they can name.
    named: HashMap<(&'a str, &'a str), usize>,
    instances: Vec<Instances<'a>>,
    reads: Reads<'a>,
}

/// The instances that one module and name can stand for.
pub(super) struct Instances<'a> {
    /// Whether every one is of an own class.
    own: bool,
    pub(super) types: Vec<&'a str>,
}

impl<'a> Owners<'a> {
    /// The lookups over `summaries`, with `used` the names that all of them read.
    pub(super) fn new(summaries: &'a BTreeMap<String, FileSummary>, used: &HashSet<&'a str>) -> Self {
        let bases = class_bases(used);
        let mut owners = Self {
            packages: packages(summaries),
            modules: modules(summaries),
            classes: bases.keys().copied().collect(),
            own_classes: HashSet::new(),
            exceptions: Exceptions::default(),
            named: HashMap::new(),
            instances: Vec::new(),
            reads: Reads::default(),
        };
        let hierarchy = Hierarchy::of(&owners, &bases);
        owners.own_classes = without_library_heirs(&owners, &bases, &hierarchy);
        owners.exceptions = Exceptions::of(&owners, &bases, &hierarchy);
        owners.add_instances(summaries);
        owners.reads = Reads::of(&owners, summaries, &hierarchy);
        owners
    }

    /// Whether the object an attribute is stored on is the code's own, or a class or module of the
    /// project. An owner that nobody can name, or one of a library, may read the attribute itself.
    pub(super) fn owns(&self, detail: &str) -> bool {
        if let Some(owner) = detail.strip_prefix(OWNER) {
            return self.is_own_type(owner);
        }
        if let Some(imported) = detail.strip_prefix(IMPORT) {
            return self.owns_imported(imported);
        }
        if let Some(name) = detail.strip_prefix(REFERENCE) {
            return name.split('.').all(|part| self.classes.contains(part)) && self.own_classes.contains(last_part(name));
        }
        detail != UNKNOWN_OWNER
    }

    /// Whether code of the project reads the attributes of the object that `detail` names, without
    /// spelling their names.
    pub(super) fn reads_by_name(&self, detail: &str) -> bool {
        self.reads.cover(self, detail)
    }

    fn owns_imported(&self, imported: &str) -> bool {
        if !self.is_local(imported) {
            return false;
        }
        let class = last_part(imported);
        if self.classes.contains(class) {
            return self.own_classes.contains(class);
        }
        self.is_module(imported) || self.instance(imported).is_some_and(|found| found.own)
    }

    /// Whether a dotted name can stand for something of the project: a bare name of the file, a
    /// relative import, or an import of one of the project's modules.
    pub(super) fn is_local(&self, dotted: &str) -> bool {
        dotted.starts_with('.') || dotted.split_once('.').is_none_or(|(first, _)| self.packages.contains(first))
    }

    fn is_own_type(&self, dotted: &str) -> bool {
        self.is_local(dotted) && self.own_classes.contains(last_part(dotted))
    }

    /// Whether the dotted name is a module or package of the project, wherever the source root is.
    pub(super) fn is_module(&self, dotted: &str) -> bool {
        self.modules.contains(module_path(dotted).as_str())
    }

    /// The instances that a module of the project creates under the imported name.
    pub(super) fn instance(&self, dotted: &str) -> Option<&Instances<'a>> {
        let dotted = dotted.trim_start_matches('.');
        let (module, name) = dotted.rsplit_once('.').unwrap_or(("", dotted));
        let at = self.named.get(&(module.replace('.', "/").as_str(), name)).copied();
        at.map(|at| &self.instances[at])
    }

    /// The project class that a dotted name stands for.
    pub(super) fn project_class(&self, dotted: &'a str) -> Option<&'a str> {
        let class = last_part(dotted);
        (self.is_local(dotted) && self.classes.contains(class)).then_some(class)
    }

    fn add_instances(&mut self, summaries: &'a BTreeMap<String, FileSummary>) {
        for (path, summary) in summaries {
            let Some(module) = path.strip_suffix(PYTHON_SUFFIX) else { continue };
            let module = without_package_file(module);
            for (name, typed) in summary.used_names.iter().filter_map(|entry| entry.strip_prefix(INSTANCE_ENTRY)?.split_once('=')) {
                let (own, class) = (self.is_own_type(typed), self.project_class(typed));
                for suffix in trailing_runs(module) {
                    let at = *self.named.entry((suffix, name)).or_insert(self.instances.len());
                    if at == self.instances.len() {
                        self.instances.push(Instances { own: true, types: Vec::new() });
                    }
                    self.instances[at].own &= own;
                    self.instances[at].types.extend(class);
                }
            }
        }
    }
}

pub(super) fn last_part(dotted: &str) -> &str {
    dotted.rsplit('.').next().unwrap_or(dotted)
}

pub(super) fn module_path(dotted: &str) -> String {
    dotted.trim_start_matches('.').replace('.', "/")
}

/// The classes of `bases` that are not of a library: a class is of one when a base of it is
/// outside the project, or is of a library itself. Bases can form a cycle.
fn without_library_heirs<'a>(
    owners: &Owners<'a>,
    bases: &HashMap<&'a str, Vec<&'a str>>,
    hierarchy: &Hierarchy<'a>,
) -> HashSet<&'a str> {
    let outside = |base: &str| !PLAIN_BASES.contains(&base) && !EXCEPTION_BASES.contains(&base);
    let library = heirs_of(owners, bases, hierarchy, outside);
    owners.classes.difference(&library).copied().collect()
}

/// The classes with a base outside the project that `picked` accepts, and those that derive from
/// them.
pub(super) fn heirs_of<'a>(
    owners: &Owners<'a>,
    bases: &HashMap<&'a str, Vec<&'a str>>,
    hierarchy: &Hierarchy<'a>,
    picked: impl Fn(&str) -> bool,
) -> HashSet<&'a str> {
    let outside = |base: &&'a str| owners.project_class(base).is_none() && picked(base);
    let direct = bases.iter().filter(|(_, of_name)| of_name.iter().any(outside)).map(|(&name, _)| name);
    reached(direct.collect(), &hierarchy.heirs)
}

/// The path of a module without its suffix; a package file stands for its folder.
pub(super) fn without_package_file(module: &str) -> &str {
    let (folder, name) = module.rsplit_once('/').unwrap_or(("", module));
    if name == PACKAGE_FILE { folder } else { module }
}

/// The path, each of its ends that starts at a folder, and the empty one that any module matches.
pub(super) fn trailing_runs(path: &str) -> impl Iterator<Item = &str> {
    let inner = path.match_indices('/').map(|(slash, _)| &path[slash + 1..]);
    std::iter::once(path).chain(inner).chain(std::iter::once(""))
}

/// The bases of every class of the project, those of all the classes of a name together.
fn class_bases<'a>(used: &HashSet<&'a str>) -> HashMap<&'a str, Vec<&'a str>> {
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, bases) in used.iter().filter_map(|entry| entry.strip_prefix(CLASS_ENTRY)?.split_once('=')) {
        found.entry(name).or_default().extend(bases.split(',').filter(|base| !base.is_empty()));
    }
    found
}

/// Every contiguous run of path parts of every Python file without its suffix.
fn modules(summaries: &BTreeMap<String, FileSummary>) -> HashSet<&str> {
    let mut found = HashSet::new();
    for path in summaries.keys().filter_map(|path| path.strip_suffix(PYTHON_SUFFIX)) {
        let starts = std::iter::once(0).chain(path.match_indices('/').map(|(slash, _)| slash + 1));
        for start in starts {
            let rest = &path[start..];
            let ends = rest.match_indices('/').map(|(slash, _)| slash).chain(std::iter::once(rest.len()));
            found.extend(ends.map(|end| &rest[..end]));
        }
    }
    found
}

/// The first folder of a path, or the file's name without its suffix at the root; any folder of the
/// path counts, since a scan may start above the source root.
fn packages(summaries: &BTreeMap<String, FileSummary>) -> HashSet<&str> {
    summaries
        .keys()
        .filter(|path| path.ends_with(PYTHON_SUFFIX))
        .flat_map(|path| path.trim_end_matches(PYTHON_SUFFIX).split('/'))
        .collect()
}
