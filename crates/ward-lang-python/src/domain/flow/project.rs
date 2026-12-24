//! The exception classes a project declares, by the dotted name through which other files import
//! them, with their bases resolved through the imports of the file that declares them (relative
//! imports and re-exports of a package included). A file is parsed only when a class header names
//! a base the scan looks for, or a class it already found. Classes defined directly in a module are
//! found; a class nested in a function or an `if` is not.

use super::{Aliases, declared_never, import_aliases, module_name, top_level_class_bases};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::ProjectContext;
use ward_analysis_engine::domain::regex::{Builtin, StdBuiltin};

const ALIAS: &str = "=";
const LIBRARY_EXCEPTIONS: [&str; 5] = ["KeyboardInterrupt", "SystemExit", "GeneratorExit", "StopIteration", "StopAsyncIteration"];
const ENUMS: [&str; 6] = ["Enum", "IntEnum", "StrEnum", "Flag", "IntFlag", "ReprEnum"];

/// The classes of a project: the dotted names of their bases by dotted name. A name through which
/// a class is only re-exported has one base that starts with `=` and names the class.
pub type ProjectClasses = BTreeMap<String, Vec<String>>;

/// The classes of the project that derive from a built-in or library exception.
#[must_use]
pub fn exceptions(project: &ProjectContext) -> ProjectClasses {
    scan(project, |word| ["Exception", "Error", "Warning"].iter().any(|end| word.ends_with(end)) || LIBRARY_EXCEPTIONS.contains(&word))
}

/// The dotted names of the classes of the project that derive from an enum class.
#[must_use]
pub fn enums(project: &ProjectContext) -> BTreeSet<String> {
    let classes = scan(project, |word| ENUMS.contains(&word));
    classes
        .keys()
        .filter(|name| derives_enum(&classes, name, 0))
        .cloned()
        .collect()
}

const NEVER_ANNOTATION: &str =
    "->\\s*['\"]?(?:\\w+\\.)*(?:NoReturn|Never)\\b|\\bimport\\b[^\\n]*\\b(?:NoReturn|Never)\\b";

/// The dotted names (`module.function`) of the module-level functions of the project annotated
/// `-> NoReturn` or `-> Never`, with the names through which other modules re-export them.
#[must_use]
pub fn never_returning(project: &ProjectContext) -> BTreeSet<String> {
    let mut files = Files::new(project);
    let annotated = Builtin::new(NEVER_ANNOTATION);
    files.read(|unit, _| annotated.is_match(unit.text()));
    let mut names = BTreeSet::new();
    for file in files.parsed.values() {
        for module in &file.modules {
            names.extend(file.never.iter().map(|name| format!("{module}.{name}")));
        }
    }
    loop {
        let found = last_segments(names.iter());
        files.read(|_, words| words.imports_one_of(&found));
        let known = names.len();
        for file in files.parsed.values() {
            for module in &file.modules {
                for (alias, target) in &file.imports {
                    if names.contains(target) {
                        names.insert(format!("{module}.{alias}"));
                    }
                }
            }
        }
        if names.len() == known {
            return names;
        }
    }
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

/// The class that `id` names, following the re-exports of the project.
#[must_use]
pub fn canonical(classes: &ProjectClasses, id: &str) -> String {
    let mut current = id.to_owned();
    for _ in 0..=classes.len() {
        let Some(target) = alias_target(classes.get(&current)) else {
            return current;
        };
        current = target;
    }
    current
}

/// The bases of the class that `id` names, following a re-export.
#[must_use]
pub fn bases_of(classes: &ProjectClasses, id: &str) -> Vec<String> {
    classes
        .get(&canonical(classes, id))
        .cloned()
        .unwrap_or_default()
}

/// A value that changes when a class, a base or a re-export of the project changes.
#[must_use]
pub fn digest(classes: &ProjectClasses) -> String {
    classes
        .iter()
        .map(|(name, bases)| format!("{name}={}", bases.join(",")))
        .collect::<Vec<_>>()
        .join("\n")
}

fn alias_target(bases: Option<&Vec<String>>) -> Option<String> {
    match bases?.as_slice() {
        [only] => only.strip_prefix(ALIAS).map(str::to_owned),
        _ => None,
    }
}

/// What the scans read of a file; its tree is dropped, because a project has thousands of them.
struct Parsed {
    bases: HashMap<String, Vec<String>>,
    never: HashSet<String>,
    imports: Aliases,
    modules: BTreeSet<String>,
}

/// The words of a file that decide whether a scan reads it.
struct Words<'p> {
    /// Those between the parentheses of a class header.
    bases: HashSet<&'p str>,
    /// Those after `import`, on its line or in its parentheses.
    imported: HashSet<&'p str>,
}

impl<'p> Words<'p> {
    fn imports_one_of(&self, names: &HashSet<&str>) -> bool {
        self.imported.iter().any(|word| names.contains(word))
    }
}

/// The patterns that find the `Words` of a file.
struct WordPatterns {
    header: StdBuiltin,
    imports: [StdBuiltin; 2],
}

impl WordPatterns {
    fn new() -> Self {
        Self {
            header: StdBuiltin::new(r"(?m)^[ \t]*class[ \t]+\w+[ \t]*\(([^)]*)"),
            imports: [StdBuiltin::new(r"\bimport\b([^\n(]*)"), StdBuiltin::new(r"\bimport\s*\(([^)]*)")],
        }
    }

    fn of<'t>(&self, text: &'t str) -> Words<'t> {
        let words = |pattern: &StdBuiltin| -> Vec<&'t str> {
            let groups = pattern.captures_iter(text).filter_map(|found| found.get(1));
            groups.flat_map(|group| group.as_str().split(|c: char| !(c.is_alphanumeric() || c == '_'))).filter(|word| !word.is_empty()).collect()
        };
        Words { bases: words(&self.header).into_iter().collect(), imported: self.imports.iter().flat_map(words).collect() }
    }
}

struct Files<'p> {
    project: &'p ProjectContext,
    /// The Python files that no round has read yet.
    unread: Vec<(&'p SourceUnit, Words<'p>)>,
    paths: HashSet<&'p str>,
    parsed: BTreeMap<String, Parsed>,
}

impl<'p> Files<'p> {
    fn new(project: &'p ProjectContext) -> Self {
        let units: Vec<&SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Python).collect();
        let patterns = WordPatterns::new();
        let words = project.limit.map(&units, |unit| patterns.of(unit.text()));
        Self {
            project,
            unread: units.into_iter().zip(words).collect(),
            paths: project.units.iter().map(SourceUnit::path).collect(),
            parsed: BTreeMap::new(),
        }
    }

    /// Parses the files not read yet that `wanted` accepts, on the threads of the project.
    fn read(&mut self, wanted: impl Fn(&SourceUnit, &Words) -> bool + Sync) {
        let accepted = self.project.limit.map(&self.unread, |(unit, words)| wanted(unit, words));
        let mut accepted = accepted.into_iter();
        let (chosen, unread): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unread).into_iter().partition(|_| accepted.next() == Some(true));
        self.unread = unread;
        let read = self.project.limit.map(&chosen, |(unit, _)| self.read_one(unit));
        for ((unit, _), parsed) in chosen.into_iter().zip(read) {
            if let Some(parsed) = parsed {
                self.parsed.insert(unit.path().to_owned(), parsed);
            }
        }
    }

    /// The file of `unit`, or none when it does not parse.
    fn read_one(&self, unit: &SourceUnit) -> Option<Parsed> {
        let result = self.project.frontend.parse(unit);
        result.diagnostics.is_empty().then(|| {
            let imports = import_aliases(&result.tree, Some(unit.path()));
            Parsed {
                bases: top_level_class_bases(&result.tree),
                never: declared_never(&result.tree, &imports),
                modules: module_names(unit.path(), &self.paths),
                imports,
            }
        })
    }
}

/// The names under which a file can be imported: from the project root and from its package.
fn module_names(path: &str, paths: &HashSet<&str>) -> BTreeSet<String> {
    let mut modules = BTreeSet::new();
    modules.extend(module_name(path));
    modules.extend(package_module(path, paths));
    modules
}

fn package_module(path: &str, paths: &HashSet<&str>) -> Option<String> {
    let parts: Vec<&str> = path.strip_suffix(".py")?.split('/').collect();
    let mut first = parts.len() - 1;
    for folder in (0..parts.len().saturating_sub(1)).rev() {
        if !paths.contains(format!("{}/__init__.py", parts[..=folder].join("/")).as_str()) {
            break;
        }
        first = folder;
    }
    let below = &parts[first..];
    let named = if below.last() == Some(&"__init__") {
        &below[..below.len() - 1]
    } else {
        below
    };
    (!named.is_empty()).then(|| named.join("."))
}

/// The classes whose bases lead to a word that `root` accepts. A file is read when a class header
/// names such a word or a class already found, or when it imports a class already found.
fn scan(project: &ProjectContext, root: impl Fn(&str) -> bool + Sync) -> ProjectClasses {
    let mut files = Files::new(project);
    let mut classes: ProjectClasses = BTreeMap::new();
    files.read(|_, words| words.bases.iter().any(|word| root(word)));
    loop {
        let known = classes.len() + files.parsed.len();
        for file in files.parsed.values() {
            collect(file, &mut classes);
        }
        let found = last_segments(classes.keys());
        files.read(|_, words| words.bases.iter().any(|word| root(word) || found.contains(word)) || words.imports_one_of(&found));
        if classes.len() + files.parsed.len() <= known {
            return classes;
        }
    }
}

/// The last segments of the dotted names.
fn last_segments<'a>(qualified: impl Iterator<Item = &'a String>) -> HashSet<&'a str> {
    qualified.map(|name| name.rsplit('.').next().unwrap_or(name)).collect()
}

fn collect(file: &Parsed, classes: &mut ProjectClasses) {
    let declared = &file.bases;
    let local: HashSet<&String> = declared.keys().collect();
    for module in &file.modules {
        for (name, bases) in declared {
            classes.insert(
                format!("{module}.{name}"),
                resolved(bases, file, module, &local),
            );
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
fn resolved(
    bases: &[String],
    file: &Parsed,
    module: &str,
    local: &HashSet<&String>,
) -> Vec<String> {
    bases
        .iter()
        .map(|base| {
            qualify(base, &file.imports).unwrap_or_else(|| {
                if local.contains(base) {
                    format!("{module}.{base}")
                } else {
                    base.clone()
                }
            })
        })
        .collect()
}

/// The full dotted name `name` stands for through the imports, when its root is imported.
#[must_use]
pub fn qualify(name: &str, imports: &HashMap<String, String>) -> Option<String> {
    let dot = name.find('.');
    let module = imports.get(dot.map_or(name, |at| &name[..at]))?;
    Some(dot.map_or_else(|| module.clone(), |at| format!("{module}{}", &name[at..])))
}
