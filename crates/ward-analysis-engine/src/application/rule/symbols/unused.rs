//! The unused-definition rules, over the summaries of the whole project. A definition is unused
//! only if no file spells its name, so the rules need every summary and run once per run.
//!
//! shortcut: the checks are by name and by file name, with no entry-point tables or string
//! lookups, so a definition reached only through `getattr` or a packaging entry point is
//! reported; upgrade by reading `pyproject.toml` entry points.

use crate::domain::rule::RuleDefinition;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, FileSummary, FindingDetail, Symbol,
};

const PYTHON_SUFFIX: &str = ".py";
const DUNDER: &str = "__";
const TEST_PREFIX: &str = "test";
const ENTRY_FUNCTION: &str = "main";
// Django calls clean_<field> of a form by name.
const FORM_CLEANER: &str = "clean_";
const TEMPLATE_SUFFIXES: [&str; 5] = [".html", ".jinja", ".jinja2", ".j2", ".txt"];
// Files whose definitions are found by name: package roots, test discovery and setup scripts.
const DISCOVERED_FILES: [&str; 4] = ["__init__.py", "__main__.py", "conftest.py", "setup.py"];

/// The kind of declaration an unused-definition rule reports: the symbol kind it reads from a
/// summary.
fn kind_of(rule_id: &str) -> Option<&'static str> {
    match rule_id {
        "ward:python/unused-function" => Some("function"),
        "ward:python/unused-class" => Some("class"),
        "ward:python/unused-method" => Some("method"),
        "ward:python/unused-property" => Some("property"),
        "ward:python/unused-attribute" => Some("attribute"),
        _ => None,
    }
}

/// Whether `rule` is one of the unused-definition rules of Python.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    rule.covers(AnalysisLanguage::Python) && kind_of(rule.id()).is_some()
}

/// The findings of the unused-definition `rules` over `summaries`; the words of the template files
/// count as used names, since a template reads the members of the objects it renders by name.
pub(super) fn findings(
    rules: &[&RuleDefinition],
    summaries: &BTreeMap<String, FileSummary>,
    files: &BTreeMap<String, String>,
) -> Vec<AnalysisFinding> {
    let mut used: BTreeSet<String> = summaries
        .values()
        .flat_map(|summary| summary.used_names.iter().cloned())
        .collect();
    used.extend(template_words(files));
    rules
        .iter()
        .flat_map(|rule| rule_findings(rule, summaries, &used))
        .collect()
}

fn rule_findings(
    rule: &RuleDefinition,
    summaries: &BTreeMap<String, FileSummary>,
    used: &BTreeSet<String>,
) -> Vec<AnalysisFinding> {
    let Some(kind) = kind_of(rule.id()) else {
        return Vec::new();
    };
    summaries
        .values()
        .filter(|summary| scans(&summary.path))
        .flat_map(|summary| {
            summary
                .declared
                .iter()
                .filter(|symbol| symbol.kind == kind && !used.contains(&symbol.name) && !exempt(symbol))
                .filter_map(|symbol| finding(rule, &summary.path, symbol, kind))
        })
        .collect()
}

/// Whether the rules scan the file at `path`.
fn scans(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.ends_with(PYTHON_SUFFIX)
        && !DISCOVERED_FILES.contains(&name)
        && !name.starts_with(&format!("{TEST_PREFIX}_"))
        && !name.ends_with(&format!("_{TEST_PREFIX}{PYTHON_SUFFIX}"))
}

/// Whether `symbol` is exempt from every unused-definition rule: a dunder, a test, a Django form
/// cleaner, or the `main` entry point.
fn exempt(symbol: &Symbol) -> bool {
    let name = symbol.name.as_str();
    (name.starts_with(DUNDER) && name.ends_with(DUNDER))
        || name.starts_with(TEST_PREFIX)
        || (name.starts_with(FORM_CLEANER) && symbol.kind == "method")
        || name == ENTRY_FUNCTION
}

fn finding(
    rule: &RuleDefinition,
    path: &str,
    symbol: &Symbol,
    kind: &str,
) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: rule.id().to_owned(),
        severity: rule.severity(),
        message: format!("unused {kind} '{}' is not used in any file", symbol.name),
    };
    let position = (symbol.span.start_line(), symbol.span.start_column());
    AnalysisFinding::new(detail, Some(path.to_owned()), Some(position)).ok()
}

/// The identifiers that the template files spell, such as the `get_n_down` of
/// `{{ project.get_n_down }}`.
fn template_words(files: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    for (path, text) in files {
        if TEMPLATE_SUFFIXES.iter().any(|suffix| path.ends_with(suffix)) {
            collect_words(text, &mut words);
        }
    }
    words
}

fn collect_words(text: &str, words: &mut BTreeSet<String>) {
    let mut current = String::new();
    for character in text.chars().chain(std::iter::once(' ')) {
        if character.is_ascii_alphanumeric() || character == '_' {
            current.push(character);
        } else {
            push_word(&mut current, words);
        }
    }
}

/// A word starts with a letter or an underscore; digits only continue it.
fn push_word(current: &mut String, words: &mut BTreeSet<String>) {
    let word = std::mem::take(current);
    let start = word.find(|c: char| c.is_ascii_alphabetic() || c == '_');
    if let Some(start) = start {
        words.insert(word[start..].to_owned());
    }
}
