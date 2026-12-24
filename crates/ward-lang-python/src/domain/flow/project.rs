//! The exception classes a project declares, by the dotted name through which other files import
//! them, with their bases resolved through the imports of the file that declares them (relative
//! imports and re-exports of a package included). A file is parsed only when a class header names
//! a base the scan looks for, or a class it already found. Classes defined directly in a module are
//! found; a class nested in a function or an `if` is not.

use super::{Aliases, declared_never, import_aliases, module_name, top_level_class_bases};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::ProjectContext;
use ward_analysis_engine::domain::regex::Builtin;

const ALIAS: &str = "=";
const EXCEPTIONS: &str = "\\w*(?:Exception|Error|Warning)|KeyboardInterrupt|SystemExit|GeneratorExit|StopIteration|StopAsyncIteration";
const ENUMS: &str = "Enum|IntEnum|StrEnum|Flag|IntFlag|ReprEnum";
const NOTHING: &str = "(?!)";

/// The classes of a project: the dotted names of their bases by dotted name. A name through which
/// a class is only re-exported has one base that starts with `=` and names the class.
pub type ProjectClasses = BTreeMap<String, Vec<String>>;

/// The classes of the project that derive from a built-in or library exception.
#[must_use]
pub fn exceptions(project: &ProjectContext) -> ProjectClasses {
    scan(project, EXCEPTIONS)
}

/// The dotted names of the classes of the project that derive from an enum class.
#[must_use]
pub fn enums(project: &ProjectContext) -> BTreeSet<String> {
    let classes = scan(project, ENUMS);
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
    files.read(&Builtin::new(NEVER_ANNOTATION));
    let mut names = BTreeSet::new();
    for file in files.parsed.values() {
        let declared = declared_never(&file.tree, &file.imports);
        for module in &file.modules {
            names.extend(declared.iter().map(|name| format!("{module}.{name}")));
        }
    }
    loop {
        files.read(&interesting_never(&names));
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

fn interesting_never(names: &BTreeSet<String>) -> Builtin {
    let alternatives = alternatives(names.iter());
    if alternatives.is_empty() {
        return Builtin::new(NOTHING);
    }
    Builtin::new(&importing(names.iter()))
}

fn derives_enum(classes: &ProjectClasses, id: &str, depth: usize) -> bool {
    depth <= classes.len()
        && bases_of(classes, id).iter().any(|base| {
            let last = base.rsplit('.').next().unwrap_or(base);
            let root = ENUMS.split('|').any(|name| name == last)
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

struct Parsed {
    tree: SyntaxNode,
    imports: Aliases,
    modules: BTreeSet<String>,
}

struct Files<'p> {
    project: &'p ProjectContext,
    paths: HashSet<&'p str>,
    parsed: BTreeMap<String, Parsed>,
    unreadable: HashSet<String>,
}

impl<'p> Files<'p> {
    fn new(project: &'p ProjectContext) -> Self {
        Self {
            project,
            paths: project.units.iter().map(SourceUnit::path).collect(),
            parsed: BTreeMap::new(),
            unreadable: HashSet::new(),
        }
    }

    /// Parses the Python files not read yet whose text matches `pattern`, on the threads of the
    /// project: a large project has thousands of files, and each round searches all of them.
    fn read(&mut self, pattern: &Builtin) {
        let unread: Vec<&SourceUnit> = self
            .project
            .units
            .iter()
            .filter(|unit| {
                unit.language() == AnalysisLanguage::Python
                    && !self.parsed.contains_key(unit.path())
                    && !self.unreadable.contains(unit.path())
            })
            .collect();
        let read = self.project.limit.map(&unread, |unit| {
            pattern.is_match(unit.text()).then(|| self.read_one(unit))
        });
        for (unit, outcome) in unread.into_iter().zip(read) {
            match outcome {
                Some(Some(parsed)) => {
                    self.parsed.insert(unit.path().to_owned(), parsed);
                }
                Some(None) => {
                    self.unreadable.insert(unit.path().to_owned());
                }
                None => {}
            }
        }
    }

    /// The file of `unit`, or none when it does not parse.
    fn read_one(&self, unit: &SourceUnit) -> Option<Parsed> {
        let result = self.project.frontend.parse(unit);
        result.diagnostics.is_empty().then(|| Parsed {
            imports: import_aliases(&result.tree, Some(unit.path())),
            modules: module_names(unit.path(), &self.paths),
            tree: result.tree,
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

fn scan(project: &ProjectContext, seed: &str) -> ProjectClasses {
    let mut files = Files::new(project);
    let mut classes: ProjectClasses = BTreeMap::new();
    files.read(&interesting(seed, &classes));
    loop {
        let known = classes.len() + files.parsed.len();
        for file in files.parsed.values() {
            collect(file, &mut classes);
        }
        files.read(&interesting(seed, &classes));
        if classes.len() + files.parsed.len() <= known {
            return classes;
        }
    }
}

/// A class header with a base the scan looks for, or an import of a class it found.
fn interesting(seed: &str, classes: &ProjectClasses) -> Builtin {
    let names = if classes.is_empty() {
        seed.to_owned()
    } else {
        format!("{seed}|{}", alternatives(classes.keys()))
    };
    let pattern = format!(
        "(?m)^[ \\t]*class[ \\t]+\\w+[ \\t]*\\([^)]*\\b(?:{names})\\b|{}",
        importing(classes.keys())
    );
    Builtin::new(&pattern)
}

fn importing<'a>(qualified: impl Iterator<Item = &'a String>) -> String {
    let names = alternatives(qualified);
    if names.is_empty() {
        return NOTHING.to_owned();
    }
    format!("\\bimport\\b[^\\n(]*\\b(?:{names})\\b|\\bimport\\s*\\([^)]*\\b(?:{names})\\b")
}

/// The last segments of the dotted names, quoted and joined as alternatives.
fn alternatives<'a>(qualified: impl Iterator<Item = &'a String>) -> String {
    let last: BTreeSet<String> = qualified
        .map(|name| name.rsplit('.').next().unwrap_or(name).to_owned())
        .map(|name| regex_quote(&name))
        .collect();
    last.into_iter().collect::<Vec<_>>().join("|")
}

fn regex_quote(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_alphanumeric() || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

fn collect(file: &Parsed, classes: &mut ProjectClasses) {
    let declared = top_level_class_bases(&file.tree);
    let local: HashSet<&String> = declared.keys().collect();
    for module in &file.modules {
        for (name, bases) in &declared {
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
