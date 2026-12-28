//! The import rules that a project configures (listed modules, banned aliases, required
//! imports), parentheses that enclose a whole condition, receivers with a default value and
//! docstring summaries that are not in the imperative mood.
use crate::domain::places::Places;
use super::statements::body;
use super::bodies::child;
use super::docstring::{body as docstring_body, docstring};
use super::helpers::{decorator_names, is_token, of_kinds, property_accessor, unwrap_any};
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, text};

// ---- reading imports ----

/// One name an import statement brings in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    module: String,
    name: Option<String>,
    alias: Option<String>,
}

impl Entry {
    /// The dotted path the entry names: the module, and the imported name of a `from` import.
    fn path(&self) -> String {
        match &self.name {
            Some(name) if name != "*" => format!("{}.{name}", self.module),
            _ => self.module.clone(),
        }
    }

    fn lies_in(&self, wanted: &str) -> bool {
        [self.module.as_str(), &self.path()].iter().any(|path| {
            path == &wanted || path.strip_prefix(wanted).is_some_and(|rest| rest.starts_with('.'))
        })
    }
}

fn tokens(node: &SyntaxNode) -> Vec<String> {
    leaves(node)
        .into_iter()
        .filter(|leaf| !matches!(leaf.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT"))
        .map(text)
        .collect()
}

fn groups(words: &[String]) -> Vec<Vec<&str>> {
    words
        .split(|word| word == ",")
        .map(|group| group.iter().map(String::as_str).filter(|w| *w != "(" && *w != ")").collect::<Vec<_>>())
        .filter(|group| !group.is_empty())
        .collect()
}

fn alias_of(group: &[&str]) -> Option<String> {
    group.iter().position(|w| *w == "as").and_then(|at| group.get(at + 1)).map(|w| (*w).to_owned())
}

/// The entries of the words of an import statement, which start with `import` or `from`.
fn entries_of(words: &[String]) -> Vec<Entry> {
    match words.first().map(String::as_str) {
        Some("import") => groups(&words[1..])
            .iter()
            .map(|group| {
                let until = group.iter().position(|w| *w == "as").unwrap_or(group.len());
                Entry { module: group[..until].concat(), name: None, alias: alias_of(group) }
            })
            .collect(),
        Some("from") => {
            let Some(at) = words.iter().position(|w| w == "import") else { return Vec::new() };
            let module = words[1..at].concat();
            groups(&words[at + 1..])
                .iter()
                .map(|group| Entry { module: module.clone(), name: Some(group[0].to_owned()), alias: alias_of(group) })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn imports<'t>(root: &'t SyntaxNode) -> Vec<(Visit<'t>, Vec<Entry>)> {
    of_kinds(root, &["import_name", "import_from"])
        .into_iter()
        .map(|visit| {
            let entries = entries_of(&tokens(visit.node));
            (visit, entries)
        })
        .collect()
}

fn absolute(entry: &Entry) -> bool {
    !entry.module.starts_with('.')
}

fn module_level(visit: &Visit<'_>) -> bool {
    !visit.ancestors.iter().any(|a| a.kind == "funcdef" || a.kind == "lambdef")
}

fn type_checking_guard(visit: &Visit<'_>) -> bool {
    visit.ancestors.iter().filter(|a| a.kind == "if_stmt").any(|guard| {
        guard.children.get(1).is_some_and(|condition| text(condition).ends_with("TYPE_CHECKING"))
    })
}

fn listed_import(root: &SyntaxNode, wanted: &[String], keep: impl Fn(&Visit<'_>, &Entry) -> bool) -> Vec<Hit> {
    imports(root)
        .into_iter()
        .filter_map(|(visit, entries)| {
            let found = wanted
                .iter()
                .find(|w| entries.iter().filter(|e| absolute(e)).any(|e| e.lies_in(w) && keep(&visit, e)))?;
            Some(Hit::with(visit.node.span, found.clone()))
        })
        .collect()
}

/// An import of a listed module, or of a name inside it.
pub fn illegal_import(modules: Vec<String>) -> FindBoxed {
    Box::new(move |root, _| listed_import(root, &modules, |_, _| true))
}

/// An import of a listed module at the level of the module, where it runs when the file loads.
pub fn banned_module_level_import(modules: Vec<String>) -> FindBoxed {
    Box::new(move |root, _| listed_import(root, &modules, |visit, _| module_level(visit) && !type_checking_guard(visit)))
}

/// A `from` import out of a listed module.
pub fn banned_import_from(modules: Vec<String>) -> FindBoxed {
    Box::new(move |root, _| {
        imports(root)
            .into_iter()
            .filter(|(visit, entries)| visit.node.kind == "import_from" && entries.iter().any(|e| modules.contains(&e.module)))
            .map(|(visit, entries)| {
                let module = entries.first().map(|e| e.module.clone()).unwrap_or_default();
                Hit::with(visit.node.span, module)
            })
            .collect()
    })
}

/// An import that gives a module a banned alias; the list holds `module=alias` pairs.
pub fn banned_import_alias(pairs: Vec<String>) -> FindBoxed {
    Box::new(move |root, _| {
        imports(root)
            .into_iter()
            .filter_map(|(visit, entries)| {
                let banned = entries.iter().filter(|e| absolute(e)).find_map(|entry| {
                    let alias = entry.alias.as_deref()?;
                    pairs.iter().find(|pair| pair.split_once('=') == Some((entry.path().as_str(), alias)))
                })?;
                Some(Hit::with(visit.node.span, banned.clone()))
            })
            .collect()
    })
}

fn required_entries(required: &str) -> Vec<Entry> {
    let words: Vec<String> = required
        .replace(',', " , ")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    entries_of(&words)
}

/// A required import that the file lacks at its module level; a file without statements is left
/// alone.
pub fn missing_required_import(required: Vec<String>) -> FindBoxed {
    Box::new(move |root, unit| {
        if body(root).is_empty() {
            return Vec::new();
        }
        let present: BTreeSet<Entry> = imports(root)
            .into_iter()
            .filter(|(visit, _)| module_level(visit))
            .flat_map(|(_, entries)| entries)
            .map(|entry| Entry { alias: entry.alias.filter(|_| entry.name.is_some() || entry.module.contains(' ')), ..entry })
            .collect();
        let first = unit.text().chars().next().map_or(0, char::len_utf8);
        let span = Span::from_byte_range(unit.text(), 0..first).unwrap_or(Span::NOWHERE);
        required
            .iter()
            .filter(|wanted| required_entries(wanted).iter().any(|entry| !present.iter().any(|p| same_import(p, entry))))
            .map(|wanted| Hit::with(span, wanted.clone()))
            .collect()
    })
}

fn same_import(present: &Entry, wanted: &Entry) -> bool {
    present.module == wanted.module && present.name == wanted.name && (wanted.alias.is_none() || present.alias == wanted.alias)
}

// ---- parentheses around a whole condition ----

/// The tokens after which a parenthesised operand is a whole condition or value.
const CONDITION_KEYWORDS: &[&str] = &["if", "elif", "while", "return"];

fn parenthesised(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    let atom = unwrap_any(operand);
    let [open, inner, close] = atom.children.as_slice() else { return None };
    let single = inner.kind == "testlist_comp" && inner.children.len() == 1;
    let whole_line = atom.span.start_line() == atom.span.end_line();
    let walrus = leaves(inner).iter().any(|leaf| text(leaf) == ":=");
    (atom.kind == "atom" && is_token(open, "(") && is_token(close, ")") && single && whole_line && !walrus).then_some(atom)
}

/// A condition or returned value that has parentheses around all of it.
#[must_use]
pub fn unnecessary_parentheses(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt", "while_stmt", "return_stmt"])
        .into_iter()
        .flat_map(|visit| {
            let pairs: Vec<&[SyntaxNode]> = visit.node.children.windows(2).collect();
            pairs
                .into_iter()
                .filter(|pair| pair[0].children.is_empty() && CONDITION_KEYWORDS.contains(&text(&pair[0]).as_str()))
                .filter_map(|pair| parenthesised(&pair[1]))
                .map(|atom| Hit::at(atom.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- a receiver with a default ----

fn declared_in_class(visit: &Visit<'_>) -> bool {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "classdef" | "funcdef"))
        .is_some_and(|a| a.kind == "classdef")
}

fn is_static(visit: &Visit<'_>) -> bool {
    visit.ancestors.last().is_some_and(|decorated| {
        decorated.kind == "decorated" && decorator_names(decorated).iter().any(|d| d.rsplit('.').next() == Some("staticmethod"))
    })
}

/// A method whose first parameter, the receiver, has a default value.
#[must_use]
pub fn method_receiver_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| declared_in_class(visit) && !is_static(visit))
        .filter_map(|visit| {
            let list = child(visit.node, "parameters")?.children.get(1)?;
            let [first, equals, ..] = list.children.as_slice() else { return None };
            (list.kind == "typedargslist" && first.kind == "tfpdef" && is_token(equals, "=")).then(|| Hit::at(first.span))
        })
        .collect()
}

// ---- the mood of a summary ----

/// Verbs that a summary line starts with in the third person, or with an -ing form, instead of the
/// imperative. Words that are as often a plural noun are left out.
const VERBS: &[&str] = &[
    "add", "apply", "build", "calculate", "call", "cancel", "change", "check", "clean", "clear",
    "close", "collect", "compare", "compute", "configure", "connect", "construct", "convert", "copy",
    "count", "create", "decode", "define", "delete", "determine", "disable", "do", "download",
    "drop", "emit", "enable", "encode", "ensure", "evaluate", "execute", "extract", "fetch", "find",
    "format", "generate", "get", "handle", "initialize", "insert", "iterate", "load", "make",
    "merge", "move", "open", "parse", "perform", "prepare", "print", "provide", "put", "raise",
    "read", "register", "remove", "rename", "render", "replace", "reset", "resolve", "return",
    "run", "save", "search", "select", "send", "set", "show", "sort", "split", "start", "stop",
    "store", "transform", "try", "update", "upload", "validate", "verify", "wait", "wrap",
    "write", "yield",
];

fn base_forms(word: &str) -> Vec<String> {
    let mut forms = Vec::new();
    if let Some(stem) = word.strip_suffix("ies") {
        forms.push(format!("{stem}y"));
    }
    if let Some(stem) = word.strip_suffix("es") {
        forms.push(stem.to_owned());
    }
    if let Some(stem) = word.strip_suffix('s').filter(|_| !word.ends_with("ss")) {
        forms.push(stem.to_owned());
    }
    if let Some(stem) = word.strip_suffix("ing") {
        forms.extend([stem.to_owned(), format!("{stem}e")]);
        let mut chars: Vec<char> = stem.chars().collect();
        if chars.len() > 2 && chars[chars.len() - 1] == chars[chars.len() - 2] {
            chars.pop();
            forms.push(chars.into_iter().collect());
        }
    }
    forms
}

fn not_imperative(word: &str) -> bool {
    let lower = word.to_lowercase();
    !VERBS.contains(&lower.as_str()) && base_forms(&lower).iter().any(|form| VERBS.contains(&form.as_str()))
}

fn exempt_summary(visit: &Visit<'_>) -> bool {
    let name = child(visit.node, "name").map(text).unwrap_or_default();
    let decorators = visit.ancestors.last().map(|d| decorator_names(d)).unwrap_or_default();
    name.starts_with("test")
        || property_accessor(&visit.ancestors)
        || decorators.iter().any(|d| matches!(d.rsplit('.').next(), Some("override" | "overload")))
}

/// A function whose docstring summary starts with a verb in the third person or an -ing form.
#[must_use]
pub fn non_imperative_mood(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    non_imperative_summaries(root, &Places::new(unit.text()))
}

/// The finder with the places of the file.
pub fn non_imperative_summaries(root: &SyntaxNode, places: &Places<'_>) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| !exempt_summary(visit))
        .filter_map(|visit| {
            let leaf = docstring(visit.node)?;
            let summary = docstring_body(leaf);
            let word = summary.split_whitespace().next()?.trim_end_matches(|c: char| !c.is_alphabetic());
            if !not_imperative(word) {
                return None;
            }
            let token = text(leaf);
            let at = places.range(&leaf.span)?.start + token.find(word)?;
            Some(Hit::with(places.span(at..at + word.len())?, word))
        })
        .collect()
}
