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
        if visit
            .ancestors
            .iter()
            .any(|a| matches!(a.kind.as_str(), "funcdef" | "classdef"))
        {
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

fn first_party(paths: &[&String]) -> BTreeSet<String> {
    paths
        .iter()
        .map(|path| {
            let first = path.split('/').next().unwrap_or(path);
            first.strip_suffix(".py").unwrap_or(first).to_owned()
        })
        .collect()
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
        let parties = first_party(&trees.keys().collect::<Vec<_>>());
        trees
            .iter()
            .flat_map(|(path, root)| {
                self.misordered(root, &parties)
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
