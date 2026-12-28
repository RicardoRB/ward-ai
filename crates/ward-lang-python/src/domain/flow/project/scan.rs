//! The exception classes a project declares, by the dotted name through which other files import
//! them, with their bases resolved through the imports of the file that declares them (relative
//! imports and re-exports of a package included), its enum classes and its functions that never
//! return. A file is read only when the words of its class headers or imports name something the
//! scan looks for, or has found. Classes defined directly in a module are found; a class nested in
//! a function or an `if` is not.

use super::facts::{Declared, Words};
use super::files::{ProjectFiles, Selection};
use super::{ALIAS, ProjectClasses, bases_of, canonical, qualified};
use std::collections::{BTreeSet, HashSet};

const LIBRARY_EXCEPTIONS: [&str; 5] = ["KeyboardInterrupt", "SystemExit", "GeneratorExit", "StopIteration", "StopAsyncIteration"];
const ENUMS: [&str; 6] = ["Enum", "IntEnum", "StrEnum", "Flag", "IntFlag", "ReprEnum"];

impl ProjectFiles<'_> {
    /// The classes of the project that derive from a built-in or library exception.
    pub(crate) fn exceptions(&mut self) -> ProjectClasses {
        self.classes(|word| ["Exception", "Error", "Warning"].iter().any(|end| word.ends_with(end)) || LIBRARY_EXCEPTIONS.contains(&word))
    }

    /// The dotted names of the classes of the project that derive from an enum class.
    pub(crate) fn enums(&mut self) -> BTreeSet<String> {
        let classes = self.classes(|word| ENUMS.contains(&word));
        classes
            .keys()
            .filter(|name| derives_enum(&classes, name, 0))
            .cloned()
            .collect()
    }

    /// The dotted names (`module.function`) of the module-level functions of the project annotated
    /// `-> NoReturn` or `-> Never`, with the names through which other modules re-export them.
    pub(crate) fn never_returning(&mut self) -> BTreeSet<String> {
        let mut selection = self.selection();
        self.read(&mut selection, |words| words.never_annotated);
        let mut names = BTreeSet::new();
        for (file, modules) in self.declared(&selection) {
            for module in modules {
                names.extend(file.never.iter().map(|name| format!("{module}.{name}")));
            }
        }
        loop {
            let found = last_segments(names.iter());
            self.read(&mut selection, |words| imports_one_of(words, &found));
            let known = names.len();
            self.re_exported(&selection, &mut names);
            if names.len() == known {
                return names;
            }
        }
    }

    /// Adds to `names` those under which the files read re-export one of them.
    fn re_exported(&self, selection: &Selection, names: &mut BTreeSet<String>) {
        for (file, modules) in self.declared(selection) {
            for module in modules {
                for (alias, target) in &file.imports {
                    if names.contains(target) {
                        names.insert(format!("{module}.{alias}"));
                    }
                }
            }
        }
    }

    /// The classes whose bases lead to a word that `root` accepts. A file is read when a class
    /// header names such a word or a class already found, or when it imports a class already found.
    fn classes(&mut self, root: impl Fn(&str) -> bool + Sync) -> ProjectClasses {
        let mut selection = self.selection();
        let mut classes = ProjectClasses::new();
        self.read(&mut selection, |words| words.class_bases.iter().any(|word| root(word)));
        loop {
            let known = classes.len() + selection.len();
            for (file, modules) in self.declared(&selection) {
                collect(file, modules, &mut classes);
            }
            let found = last_segments(classes.keys());
            self.read(&mut selection, |words| {
                words.class_bases.iter().any(|word| root(word) || found.contains(word.as_str())) || imports_one_of(words, &found)
            });
            if classes.len() + selection.len() <= known {
                return classes;
            }
        }
    }
}

fn imports_one_of(words: &Words, names: &HashSet<&str>) -> bool {
    words.imported.iter().any(|word| names.contains(word.as_str()))
}

fn derives_enum(classes: &ProjectClasses, id: &str, depth: usize) -> bool {
    depth <= classes.len()
        && bases_of(classes, id).iter().any(|base| {
            let last = base.rsplit('.').next().unwrap_or(base);
            let root = ENUMS.contains(&last)
                && (base == last || base.starts_with("enum."));
            root || derives_enum(classes, base, depth + 1)
        })
}

/// The last segments of the dotted names.
fn last_segments<'a>(qualified: impl Iterator<Item = &'a String>) -> HashSet<&'a str> {
    qualified.map(|name| name.rsplit('.').next().unwrap_or(name)).collect()
}

fn collect(file: &Declared, modules: &BTreeSet<String>, classes: &mut ProjectClasses) {
    for module in modules {
        for (name, bases) in &file.classes {
            classes.insert(format!("{module}.{name}"), resolved(bases, file, module));
        }
        for (alias, target) in &file.imports {
            re_export(&format!("{module}.{alias}"), target, classes);
        }
    }
}

fn re_export(name: &str, target: &str, classes: &mut ProjectClasses) {
    if classes.contains_key(target) {
        let canonical = canonical(classes, target);
        classes
            .entry(name.to_owned())
            .or_insert_with(|| vec![format!("{ALIAS}{canonical}")]);
    }
}

/// The bases by dotted name: through an import, or as a class of the same module, or as written.
fn resolved(bases: &[String], file: &Declared, module: &str) -> Vec<String> {
    bases
        .iter()
        .map(|base| {
            qualified(base, |root| file.imports.get(root)).unwrap_or_else(|| {
                if file.classes.contains_key(base) {
                    format!("{module}.{base}")
                } else {
                    base.clone()
                }
            })
        })
        .collect()
}
