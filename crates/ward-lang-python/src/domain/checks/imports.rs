//! Import statements that are ungrouped or out of order.
use super::helpers::of_kinds;
use super::stdlib::is_standard;
use super::support::{Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ProjectCheck, leaves, text};
use ward_analysis_engine::domain::rule::{ProjectMatch, RuleMatch};

const IMPORTS: &[&str] = &["import_name", "import_from"];

// ---- ungrouped-imports ----

static FROM: Pattern = Pattern::new(|| java_pattern("^from([\\w.]+)import"));
static PLAIN: Pattern = Pattern::new(|| java_pattern("^import(\\w+)"));

fn top_level(module: &str) -> Option<String> {
    if module.starts_with('.') {
        return None;
    }
    Some(module.split('.').next().unwrap_or(module).to_owned())
}

fn package_of(source: &str) -> Option<String> {
    if let Some(from) = FROM.captures(source) {
        return top_level(from.text(1));
    }
    PLAIN
        .captures(source)
        .and_then(|plain| top_level(plain.text(1)))
}

/// An import of a package that an import of another package separates from the earlier ones.
#[must_use]
pub fn ungrouped_imports(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut previous: Option<String> = None;
    for visit in of_kinds(root, IMPORTS) {
        if visit.ancestors.iter().any(|a| NESTING.contains(&a.kind.as_str())) {
            continue;
        }
        let Some(name) = package_of(&text(visit.node)) else {
            continue;
        };
        if seen.contains(&name) && previous.as_ref() != Some(&name) {
            found.push(Hit::at(visit.node.span));
        }
        seen.insert(name.clone());
        previous = Some(name);
    }
    found
}

// ---- python-import-order ----

const NESTING: &[&str] = &[
    "funcdef",
    "classdef",
    "try_stmt",
    "if_stmt",
    "while_stmt",
    "for_stmt",
    "with_stmt",
    "match_stmt",
];
const FUTURE: usize = 0;
const STANDARD: usize = 1;
const THIRD: usize = 2;
const FIRST: usize = 3;
const RELATIVE: usize = 4;

/// Reports imports that come after an import of a later group (future, standard, third party,
/// first party, relative).
pub struct ImportOrderCheck {
    message: String,
}

impl ImportOrderCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The module names each directory offers: the stems of the `.py` files in it and the names of its
/// subdirectories that are packages (hold an `__init__.py`).
pub fn modules_by_directory<'p>(paths: impl IntoIterator<Item = &'p str>) -> BTreeMap<String, BTreeSet<String>> {
    let mut index: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in paths {
        let (directory, file) = path.rsplit_once('/').unwrap_or(("", path));
        let stem = file.strip_suffix(".py").unwrap_or(file);
        index.entry(directory.to_owned()).or_default().insert(stem.to_owned());
        let named = match directory.rsplit_once('/') {
            Some(pair) => Some(pair),
            None => (!directory.is_empty()).then_some(("", directory)),
        };
        // A folder of scripts (an example, a docs folder) is no package; only `__init__.py` makes one.
        if let Some((parent, name)) = named.filter(|_| stem == "__init__") {
            index.entry(parent.to_owned()).or_default().insert(name.to_owned());
        }
    }
    index
}

/// The first-party top-level modules of the file at `path`: what the directory of the file and
/// each directory above it offers, since any of them may be where the interpreter starts. A
/// directory such as the folder a project was scanned in offers no name of its own.
pub fn first_party(path: &str, index: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut parties = BTreeSet::new();
    let mut directory = Some(path.rsplit_once('/').map_or("", |(directory, _)| directory));
    while let Some(current) = directory {
        parties.extend(index.get(current).into_iter().flatten().cloned());
        directory = match current.rsplit_once('/') {
            Some((parent, _)) => Some(parent),
            None => (!current.is_empty()).then_some(""),
        };
    }
    parties
}

/// The first-party top-level modules of the file at `path` that no nearer folder can have shadowed:
/// what the highest folder at or above the file that offers any module offers, the project's own
/// top level. A sibling file that shares a library's name is no first-party module.
pub fn project_modules(path: &str, index: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut directories = vec![path.rsplit_once('/').map_or("", |(directory, _)| directory)];
    while let Some(current) = directories.last().copied() {
        match current.rsplit_once('/') {
            Some((parent, _)) => directories.push(parent),
            None if !current.is_empty() => directories.push(""),
            None => break,
        }
    }
    directories.iter().rev().find_map(|directory| index.get(*directory).filter(|names| !names.is_empty()).cloned()).unwrap_or_default()
}

fn group_of_module(module: &str, first_party: &BTreeSet<String>) -> usize {
    let top = module.split('.').next().unwrap_or(module);
    if top == "__future__" {
        FUTURE
    } else if is_standard(top) {
        STANDARD
    } else if first_party.contains(top) {
        FIRST
    } else {
        THIRD
    }
}

fn group_of(
    visit_node: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    parties: &BTreeSet<String>,
) -> Option<usize> {
    let words = leaves(visit_node);
    if words.len() <= 1 || ancestors.iter().any(|a| NESTING.contains(&a.kind.as_str())) {
        return None;
    }
    let module = text(words[1]);
    let relative = text(words[0]) == "from" && module.starts_with('.');
    Some(if relative {
        RELATIVE
    } else {
        group_of_module(&module, parties)
    })
}

impl ImportOrderCheck {
    fn misordered(&self, root: &SyntaxNode, parties: &BTreeSet<String>) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let mut highest = FUTURE;
        for visit in of_kinds(root, IMPORTS) {
            let Some(group) = group_of(visit.node, &visit.ancestors, parties) else {
                continue;
            };
            if group < highest {
                found.push(RuleMatch::at(visit.node.span, self.message.clone()));
            }
            highest = highest.max(group);
        }
        found
    }
}

impl ProjectCheck for ImportOrderCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let index = modules_by_directory(trees.keys().map(String::as_str));
        trees
            .iter()
            .flat_map(|(path, root)| {
                self.misordered(root, &first_party(path, &index))
                    .into_iter()
                    .map(|found| ProjectMatch {
                        path: path.clone(),
                        span: found.span,
                        message: found.message,
                    })
            })
            .collect()
    }
}

// ---- python-import-sections ----

/// Reports, among imports on consecutive lines, an import of a later section that no blank line
/// separates from the section before it, and an import that sorts before its predecessor of the
/// same section: plain `import` lines come first, then `from` lines, each by module name without
/// regard to case. Relative imports are not ordered, and a pair with any line between is not
/// examined, since the line may be a comment or a statement that ends the block.
pub struct ImportSectionsCheck {
    separator_message: String,
    order_message: String,
}

impl ImportSectionsCheck {
    /// A check with the message for a missing blank line and the one for a misplaced import.
    #[must_use]
    pub const fn new(separator_message: String, order_message: String) -> Self {
        Self { separator_message, order_message }
    }
}

/// One import of the top level: where it is, its section, and its sort key (none for a statement
/// that names several modules or is relative).
struct Placed {
    start_line: usize,
    end_line: usize,
    group: usize,
    key: Option<(bool, String)>,
}

fn placed(visit_node: &SyntaxNode, ancestors: &[&SyntaxNode], parties: &BTreeSet<String>) -> Option<Placed> {
    let group = group_of(visit_node, ancestors, parties)?;
    let words = leaves(visit_node);
    let from = text(words[0]) == "from";
    let single = from || !words.iter().any(|word| text(word) == ",");
    let key = (group != RELATIVE && single).then(|| (from, text(words[1]).to_lowercase()));
    Some(Placed { start_line: visit_node.span.start_line(), end_line: visit_node.span.end_line(), group, key })
}

impl ImportSectionsCheck {
    fn problem(&self, before: &Placed, after: &Placed) -> Option<&str> {
        if after.start_line != before.end_line + 1 {
            return None;
        }
        if after.group > before.group {
            return Some(&self.separator_message);
        }
        match (&before.key, &after.key) {
            (Some(earlier), Some(later)) if after.group == before.group && later < earlier => Some(&self.order_message),
            _ => None,
        }
    }

    fn unsorted(&self, root: &SyntaxNode, parties: &BTreeSet<String>) -> Vec<RuleMatch> {
        let imports: Vec<(Placed, &SyntaxNode)> = of_kinds(root, IMPORTS)
            .into_iter()
            .filter_map(|visit| Some((placed(visit.node, &visit.ancestors, parties)?, visit.node)))
            .collect();
        imports
            .windows(2)
            .filter_map(|pair| Some(RuleMatch::at(pair[1].1.span, self.problem(&pair[0].0, &pair[1].0)?.to_owned())))
            .collect()
    }
}

impl ProjectCheck for ImportSectionsCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let index = modules_by_directory(trees.keys().map(String::as_str));
        trees
            .iter()
            .flat_map(|(path, root)| {
                self.unsorted(root, &project_modules(path, &index))
                    .into_iter()
                    .map(|found| ProjectMatch { path: path.clone(), span: found.span, message: found.message })
            })
            .collect()
    }
}
