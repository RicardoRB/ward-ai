//! Which objects of a Python project show their attributes to code that reads them by names it does
//! not spell, as the `reads:` entries of the summaries tell. Built once for the run.

use super::owners::{IMPORT, OWNER, Owners, PYTHON_SUFFIX, REFERENCE, last_part, module_path, trailing_runs, without_package_file};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::FileSummary;

// The object of a class, `self`, and the class itself.
const SELF: &str = "self:";
const CLS: &str = "cls:";
// An entry among the used names of a Python summary: whose attributes a file reads by name at run
// time, only those set on the object (`own`) or also those of its class (`all`).
const READS_ENTRY: &str = "reads:";
const ALL_ATTRIBUTES: &str = "all";
const GLOBALS: &str = "globals";

/// The project classes each class derives from, and those that derive from it.
#[derive(Default)]
pub(super) struct Hierarchy<'a> {
    bases: HashMap<&'a str, Vec<&'a str>>,
    pub(super) heirs: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Hierarchy<'a> {
    pub(super) fn of(owners: &Owners<'a>, bases: &HashMap<&'a str, Vec<&'a str>>) -> Self {
        let mut hierarchy = Self::default();
        for (&name, of_name) in bases {
            for class in of_name.iter().filter_map(|base| owners.project_class(base)) {
                hierarchy.bases.entry(name).or_default().push(class);
                hierarchy.heirs.entry(class).or_default().push(name);
            }
        }
        hierarchy
    }
}

/// `seeds` and every class that `edges` lead to from them, each visited once.
pub(super) fn reached<'a>(seeds: HashSet<&'a str>, edges: &HashMap<&'a str, Vec<&'a str>>) -> HashSet<&'a str> {
    let mut pending: Vec<&str> = seeds.iter().copied().collect();
    let mut found = seeds;
    while let Some(name) = pending.pop() {
        for &next in edges.get(name).into_iter().flatten() {
            if found.insert(next) {
                pending.push(next);
            }
        }
    }
    found
}

/// What the project reads by names that its code does not spell.
#[derive(Default)]
pub(super) struct Reads<'a> {
    /// The classes whose instances show the attributes set on them.
    instances: HashSet<&'a str>,
    /// The classes that show the attributes set on the class.
    classes: HashSet<&'a str>,
    /// The paths of the modules that an import names, which may be shorter than another import of
    /// the same module.
    imported_modules: HashSet<String>,
    /// Every trailing run of the paths of the modules read.
    module_runs: HashSet<String>,
}

impl<'a> Reads<'a> {
    /// The reads of every file. A read of an object of a class covers each class that can be part
    /// of that object: the class, those that derive from it, and all that these derive from.
    pub(super) fn of(owners: &Owners<'a>, summaries: &'a BTreeMap<String, FileSummary>, hierarchy: &Hierarchy<'a>) -> Self {
        let mut reads = Self::default();
        for (path, summary) in summaries {
            let Some(module) = path.strip_suffix(PYTHON_SUFFIX) else { continue };
            for (scope, detail) in summary.used_names.iter().filter_map(|entry| entry.strip_prefix(READS_ENTRY)?.split_once(':')) {
                if detail == GLOBALS {
                    reads.add_module(without_package_file(module));
                } else {
                    reads.add(owners, scope == ALL_ATTRIBUTES, detail);
                }
            }
        }
        let shared = |seeds| reached(reached(seeds, &hierarchy.heirs), &hierarchy.bases);
        reads.instances = shared(reads.instances);
        reads.classes = shared(reads.classes);
        reads
    }

    /// Whether the attributes stored on the object that `detail` names are read.
    pub(super) fn cover(&self, owners: &Owners<'a>, detail: &str) -> bool {
        if let Some(class) = detail.strip_prefix(SELF).or_else(|| detail.strip_prefix(OWNER)) {
            return self.instances.contains(last_part(class));
        }
        if let Some(class) = detail.strip_prefix(CLS).or_else(|| detail.strip_prefix(REFERENCE)) {
            return self.classes.contains(last_part(class));
        }
        detail.strip_prefix(IMPORT).is_some_and(|imported| self.cover_imported(owners, imported))
    }

    fn cover_imported(&self, owners: &Owners<'a>, imported: &str) -> bool {
        if owners.classes.contains(last_part(imported)) {
            return self.classes.contains(last_part(imported));
        }
        let instance = owners.instance(imported).is_some_and(|found| found.types.iter().any(|class| self.instances.contains(class)));
        instance || (owners.is_module(imported) && self.covers_module(&module_path(imported)))
    }

    /// Whether the module that an import names with `path` is read: `path` ends the path of a read
    /// module, or an import that reads one is shorter than `path`.
    fn covers_module(&self, path: &str) -> bool {
        self.module_runs.contains(path) || trailing_runs(path).any(|run| self.imported_modules.contains(run))
    }

    /// Adds a module read whose whole path is `path`. The empty path, of the root package, names no
    /// module: every path ends in it.
    fn add_module(&mut self, path: &str) {
        self.module_runs.extend(trailing_runs(path).filter(|run| !run.is_empty()).map(str::to_owned));
    }

    fn add_imported_module(&mut self, path: String) {
        self.add_module(&path);
        if !path.is_empty() {
            self.imported_modules.insert(path);
        }
    }

    fn add(&mut self, owners: &Owners<'a>, all: bool, detail: &'a str) {
        if let Some(typed) = detail.strip_prefix(SELF).or_else(|| detail.strip_prefix(OWNER)) {
            self.add_instance(owners, all, typed);
        } else if let Some(class) = detail.strip_prefix(CLS).or_else(|| detail.strip_prefix(REFERENCE)) {
            self.classes.extend(owners.project_class(class));
        } else if let Some(imported) = detail.strip_prefix(IMPORT) {
            self.add_imported(owners, all, imported);
        }
    }

    fn add_instance(&mut self, owners: &Owners<'a>, all: bool, typed: &'a str) {
        let Some(class) = owners.project_class(typed) else { return };
        self.instances.insert(class);
        if all {
            self.classes.insert(class);
        }
    }

    /// An imported name is a class, an instance that a module binds, or a module.
    fn add_imported(&mut self, owners: &Owners<'a>, all: bool, imported: &'a str) {
        if let Some(class) = owners.project_class(imported) {
            self.classes.insert(class);
            return;
        }
        if !owners.is_local(imported) {
            return;
        }
        for &class in owners.instance(imported).into_iter().flat_map(|found| &found.types) {
            self.add_instance(owners, all, class);
        }
        if owners.is_module(imported) {
            self.add_imported_module(module_path(imported));
        }
    }
}
