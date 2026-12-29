//! Whose object an attribute of a Python file is stored on. Every attribute asks, so the lookups are
//! built once for the run and each question costs a few hash lookups.

use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::FileSummary;

pub(super) const PYTHON_SUFFIX: &str = ".py";
// What the Python summary says about the object an attribute is stored on, when it is not the
// code's own: nobody can name it, or an instance of a type, a name of the file, or an imported
// name. A leading dot marks a relative import.
const UNKNOWN_OWNER: &str = "foreign";
const OWNER: &str = "owner:";
const REFERENCE: &str = "ref:";
const IMPORT: &str = "import:";
/// An attribute of `self` holding an object that an absolute import supplies, with the module
/// after the prefix.
pub(super) const IMPORTED_ATTRIBUTE: &str = "imported:";
// A class of a file with its bases, and a top-level name with the type of what it holds: entries
// among the used names of a Python summary.
const CLASS_ENTRY: &str = "class:";
const INSTANCE_ENTRY: &str = "instance:";
const PACKAGE_FILE: &str = "__init__";
// The bases that read no attribute of the class that derives from them.
const PLAIN_BASES: [&str; 17] = [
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
];

/// What the project declares that can own an attribute.
pub(super) struct Owners<'a> {
    /// The top-level names of the modules and packages that the project's own Python files make.
    packages: HashSet<&'a str>,
    /// Every contiguous run of the parts of a Python path, since the source root can be any folder.
    modules: HashSet<&'a str>,
    /// The names of the classes of the project.
    classes: HashSet<&'a str>,
    /// The classes that derive from no class outside the project that could read their attributes.
    own_classes: HashSet<&'a str>,
    /// For a module (any trailing run of a path, or none) and a top-level name: whether every
    /// instance they can name is of an own class.
    instances: HashMap<(&'a str, &'a str), bool>,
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
            instances: HashMap::new(),
        };
        owners.own_classes = owners.without_library_heirs(&bases);
        owners.instances = owners.owned_instances(summaries);
        owners
    }

    /// Whether the object an attribute is stored on is the code's own, or a class or module of the
    /// project. An owner that nobody can name, or one of a library, may read the attribute itself.
    pub(super) fn owns(&self, detail: &str) -> bool {
        if let Some(module) = detail.strip_prefix(IMPORTED_ATTRIBUTE) {
            return self.packages.contains(module);
        }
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

    fn owns_imported(&self, imported: &str) -> bool {
        if !self.is_local(imported) {
            return false;
        }
        let class = last_part(imported);
        if self.classes.contains(class) {
            return self.own_classes.contains(class);
        }
        self.is_module(imported) || self.is_own_instance(imported)
    }

    /// Whether a dotted name can stand for something of the project: a bare name of the file, a
    /// relative import, or an import of one of the project's modules.
    fn is_local(&self, dotted: &str) -> bool {
        dotted.starts_with('.') || dotted.split_once('.').is_none_or(|(first, _)| self.packages.contains(first))
    }

    fn is_own_type(&self, dotted: &str) -> bool {
        self.is_local(dotted) && self.own_classes.contains(last_part(dotted))
    }

    /// Whether the dotted name is a module or package of the project, wherever the source root is.
    fn is_module(&self, dotted: &str) -> bool {
        self.modules.contains(dotted.trim_start_matches('.').replace('.', "/").as_str())
    }

    /// Whether the imported name is an instance that a module of the project creates from a class
    /// of the project.
    fn is_own_instance(&self, dotted: &str) -> bool {
        let dotted = dotted.trim_start_matches('.');
        let (module, name) = dotted.rsplit_once('.').unwrap_or(("", dotted));
        self.instances.get(&(module.replace('.', "/").as_str(), name)) == Some(&true)
    }

    /// The classes of `bases` that are not of a library: a class is of one when a base of it is
    /// outside the project, or is of a library itself. Bases can form a cycle.
    fn without_library_heirs(&self, bases: &HashMap<&'a str, Vec<&'a str>>) -> HashSet<&'a str> {
        let mut heirs: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut library: HashSet<&str> = HashSet::new();
        for (&name, of_name) in bases {
            for base in of_name.iter().filter(|base| !PLAIN_BASES.contains(base)) {
                let class = last_part(base);
                if self.is_local(base) && self.classes.contains(class) {
                    heirs.entry(class).or_default().push(name);
                } else {
                    library.insert(name);
                }
            }
        }
        let mut pending: Vec<&str> = library.iter().copied().collect();
        while let Some(name) = pending.pop() {
            for &heir in heirs.get(name).into_iter().flatten() {
                if library.insert(heir) {
                    pending.push(heir);
                }
            }
        }
        self.classes.difference(&library).copied().collect()
    }

    fn owned_instances(&self, summaries: &'a BTreeMap<String, FileSummary>) -> HashMap<(&'a str, &'a str), bool> {
        let mut found = HashMap::new();
        for (path, summary) in summaries {
            let Some(module) = path.strip_suffix(PYTHON_SUFFIX) else { continue };
            let module = without_package_file(module);
            for (name, typed) in summary.used_names.iter().filter_map(|entry| entry.strip_prefix(INSTANCE_ENTRY)?.split_once('=')) {
                let own = self.is_own_type(typed);
                for suffix in trailing_runs(module) {
                    *found.entry((suffix, name)).or_insert(true) &= own;
                }
            }
        }
        found
    }
}

fn last_part(dotted: &str) -> &str {
    dotted.rsplit('.').next().unwrap_or(dotted)
}

/// The path of a module without its suffix; a package file stands for its folder.
fn without_package_file(module: &str) -> &str {
    let (folder, name) = module.rsplit_once('/').unwrap_or(("", module));
    if name == PACKAGE_FILE { folder } else { module }
}

/// The path, each of its ends that starts at a folder, and the empty one that any module matches.
fn trailing_runs(path: &str) -> impl Iterator<Item = &str> {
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
