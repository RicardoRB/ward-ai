//! The unused-definition rules of Python and Swift, over the summaries of the whole project. A definition is unused
//! only if no file spells its name, so the rules need every summary and run once per run.
//!
//! shortcut: the checks are by name and by file name, with no entry-point tables or string
//! lookups, so a definition reached only through `getattr` or a packaging entry point is
//! reported; upgrade by reading `pyproject.toml` entry points.

use crate::domain::rule::RuleDefinition;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, Certainty, FileSummary, FindingDetail, Symbol,
};

const PYTHON_SUFFIX: &str = ".py";
const DUNDER: &str = "__";
const TEST_PREFIX: &str = "test";
const ENTRY_FUNCTION: &str = "main";
// An attribute stored on an object other than self or cls: its class, and so whether a library
// reads it, is unknown without types, so the finding has low certainty.
const FOREIGN_ATTRIBUTE: &str = "foreign";
// An attribute stored on an object that an absolute import supplies, with the module after the
// prefix, and the bases of a class with their dotted names after theirs: the Python summary
// writes both.
const IMPORTED_ATTRIBUTE: &str = "imported:";
const CLASS_BASES: &str = "bases:";
// The classes that a test runner finds by deriving from them.
const TEST_CASE_ROOTS: [&str; 4] = [
    "unittest.TestCase",
    "unittest.case.TestCase",
    "unittest.IsolatedAsyncioTestCase",
    "unittest.async_case.IsolatedAsyncioTestCase",
];
// Django calls clean_<field> of a form by name.
const FORM_CLEANER: &str = "clean_";
const TEMPLATE_SUFFIXES: [&str; 5] = [".html", ".jinja", ".jinja2", ".j2", ".txt"];
// Files whose definitions are found by name: package roots, test discovery and setup scripts.
const DISCOVERED_FILES: [&str; 4] = ["__init__.py", "__main__.py", "conftest.py", "setup.py"];

// A name a Swift file spells only in an inheritance clause, so a protocol only conformed to is
// told apart from one used as a type.
const CONFORMANCE_PREFIX: &str = "conformance:";
const SWIFT_SUFFIX: &str = ".swift";

/// What a rule reports about a declaration nobody reads, as `UnusedDefinitionKind.Mode`.
#[derive(Clone, Copy)]
enum Mode {
    Unused,
    AssignedOnly,
    ConformanceOnly,
}

/// The language an unused-definition rule reads, as `UnusedDefinitionStrategy`.
#[derive(Clone, Copy)]
enum Strategy {
    Python,
    Swift,
}

/// The strategy, the symbol kind and the mode of an unused-definition rule.
fn binding(rule_id: &str) -> Option<(Strategy, &'static str, Mode)> {
    let python = |kind| Some((Strategy::Python, kind, Mode::Unused));
    match rule_id {
        "ward:python/unused-function" => python("function"),
        "ward:python/unused-class" => python("class"),
        "ward:python/unused-method" => python("method"),
        "ward:python/unused-property" => python("property"),
        "ward:python/unused-attribute" => python("attribute"),
        "ward:swift/unused-declaration" => Some((Strategy::Swift, "function", Mode::Unused)),
        "ward:swift/assign-only-property" => Some((Strategy::Swift, "property", Mode::AssignedOnly)),
        "ward:swift/redundant-protocol" => Some((Strategy::Swift, "protocol", Mode::ConformanceOnly)),
        _ => None,
    }
}

/// Whether `rule` is one of the unused-definition rules of Python or Swift.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    binding(rule.id()).is_some_and(|(strategy, _, _)| match strategy {
        Strategy::Python => rule.covers(AnalysisLanguage::Python),
        Strategy::Swift => rule.covers(AnalysisLanguage::Swift),
    })
}

/// The names read, assigned and only conformed to, over every summary.
struct Names<'a> {
    used: HashSet<&'a str>,
    assigned: HashSet<&'a str>,
    conformance: HashSet<&'a str>,
    test_cases: BTreeSet<String>,
    modules: BTreeSet<String>,
}

/// The findings of the unused-definition `rules` over `summaries`; the words of the template files
/// count as used names, since a template reads the members of the objects it renders by name.
pub(super) fn findings(
    rules: &[&RuleDefinition],
    summaries: &BTreeMap<String, FileSummary>,
    files: &BTreeMap<String, String>,
) -> Vec<AnalysisFinding> {
    // The names of the whole project are many and are only looked up, so the sets borrow them.
    let used: HashSet<&str> = summaries
        .values()
        .flat_map(|summary| summary.used_names.iter().map(String::as_str))
        .chain(template_words(files))
        .collect();
    let assigned = summaries
        .values()
        .flat_map(|summary| summary.assigned_names.iter().map(String::as_str))
        .collect();
    let conformance = used
        .iter()
        .filter_map(|name| name.strip_prefix(CONFORMANCE_PREFIX))
        .collect();
    let names = Names {
        used,
        assigned,
        conformance,
        test_cases: test_cases(summaries),
        modules: project_modules(summaries),
    };
    rules
        .iter()
        .flat_map(|rule| rule_findings(rule, summaries, &names))
        .collect()
}

fn rule_findings(
    rule: &RuleDefinition,
    summaries: &BTreeMap<String, FileSummary>,
    names: &Names<'_>,
) -> Vec<AnalysisFinding> {
    let Some((strategy, kind, mode)) = binding(rule.id()) else {
        return Vec::new();
    };
    summaries
        .values()
        .filter(|summary| scans(strategy, &summary.path))
        .flat_map(|summary| {
            summary
                .declared
                .iter()
                .filter(|symbol| {
                    symbol.kind == kind
                        && reports(mode, &symbol.name, names)
                        && !exempt(strategy, symbol, names)
                })
                .filter_map(|symbol| {
                    let uncertain = matches!(strategy, Strategy::Python) && in_test_folder(&summary.path);
                    finding(rule, &summary.path, symbol, message(mode, kind, &symbol.name), uncertain)
                })
        })
        .collect()
}

fn reports(mode: Mode, name: &str, names: &Names) -> bool {
    !names.used.contains(name)
        && match mode {
            Mode::Unused => true,
            Mode::AssignedOnly => names.assigned.contains(name),
            Mode::ConformanceOnly => names.conformance.contains(name),
        }
}

fn message(mode: Mode, kind: &str, name: &str) -> String {
    match mode {
        Mode::Unused => format!("unused {kind} '{name}' is not used in any file"),
        Mode::AssignedOnly => format!("property '{name}' is assigned but never read in any file"),
        Mode::ConformanceOnly => format!("protocol '{name}' is only used to conform to, never as a type"),
    }
}

fn scans(strategy: Strategy, path: &str) -> bool {
    match strategy {
        Strategy::Python => scans_python(path),
        Strategy::Swift => path.ends_with(SWIFT_SUFFIX),
    }
}

fn exempt(strategy: Strategy, symbol: &Symbol, names: &Names) -> bool {
    matches!(strategy, Strategy::Python) && (exempt_python(symbol) || found_elsewhere(symbol, names))
}

/// Whether something outside the project reads `symbol`: a test runner finds a class that derives
/// from a test case class, and a library reads the attribute of an object it supplied.
fn found_elsewhere(symbol: &Symbol, names: &Names) -> bool {
    match symbol.kind.as_str() {
        "class" => names.test_cases.contains(&symbol.name),
        "attribute" => symbol
            .detail
            .strip_prefix(IMPORTED_ATTRIBUTE)
            .is_some_and(|module| !names.modules.contains(module)),
        _ => false,
    }
}

/// The names of the classes that derive from a test case class of the standard library, directly
/// or through another class of the project, found by the name of each base.
fn test_cases(summaries: &BTreeMap<String, FileSummary>) -> BTreeSet<String> {
    let classes: Vec<(&str, Vec<&str>)> = summaries
        .values()
        .flat_map(|summary| summary.declared.iter())
        .filter(|symbol| symbol.kind == "class")
        .filter_map(|symbol| {
            let bases = symbol.detail.strip_prefix(CLASS_BASES)?;
            Some((symbol.name.as_str(), bases.split(',').collect()))
        })
        .collect();
    let mut cases = BTreeSet::new();
    loop {
        let before = cases.len();
        for (name, bases) in &classes {
            if bases.iter().any(|base| derives(base, &cases)) {
                cases.insert((*name).to_owned());
            }
        }
        if cases.len() == before {
            return cases;
        }
    }
}

fn derives(base: &str, cases: &BTreeSet<String>) -> bool {
    TEST_CASE_ROOTS.contains(&base) || cases.contains(base.rsplit('.').next().unwrap_or(base))
}

/// The top-level names of the modules and packages that the project's own Python files make: the
/// first folder of a path, or the file's name without its suffix at the root; any folder of the
/// path counts, since a scan may start above the source root.
fn project_modules(summaries: &BTreeMap<String, FileSummary>) -> BTreeSet<String> {
    summaries
        .keys()
        .filter(|path| path.ends_with(PYTHON_SUFFIX))
        .flat_map(|path| {
            path.trim_end_matches(PYTHON_SUFFIX)
                .split('/')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether the Python rules scan the file at `path`.
fn scans_python(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.ends_with(PYTHON_SUFFIX)
        && !DISCOVERED_FILES.contains(&name)
        && !name.starts_with(&format!("{TEST_PREFIX}_"))
        && !name.ends_with(&format!("_{TEST_PREFIX}{PYTHON_SUFFIX}"))
}

/// Whether a folder of `path` is named `tests` or `test`: a runner or a loader gives the modules
/// there to the code under test by name (an app factory, a plugin), so no file spells them and a
/// finding there has low certainty.
fn in_test_folder(path: &str) -> bool {
    let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
    folders.split('/').any(|folder| folder == "tests" || folder == TEST_PREFIX)
}

/// Whether `symbol` is exempt from every unused-definition rule: a dunder or sunder protocol name
/// such as `_value_`, a test, a Django form cleaner, or the `main` entry point.
fn exempt_python(symbol: &Symbol) -> bool {
    let name = symbol.name.as_str();
    (name.starts_with(DUNDER) && name.ends_with(DUNDER))
        || (name.len() > 2 && name.starts_with('_') && name.ends_with('_'))
        || name.starts_with(TEST_PREFIX)
        || (name.starts_with(FORM_CLEANER) && symbol.kind == "method")
        || name == ENTRY_FUNCTION
}

fn finding(
    rule: &RuleDefinition,
    path: &str,
    symbol: &Symbol,
    message: String,
    uncertain: bool,
) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: rule.id().to_owned(),
        severity: rule.severity(),
        message,
    };
    let position = (symbol.span.start_line(), symbol.span.start_column());
    let found = AnalysisFinding::new(detail, Some(path.to_owned()), Some(position)).ok()?;
    let unknown_class = symbol.detail == FOREIGN_ATTRIBUTE || symbol.detail.starts_with(IMPORTED_ATTRIBUTE);
    Some(if uncertain || unknown_class { found.with_certainty(Certainty::Low) } else { found })
}

/// The identifiers that the template files spell, such as the `get_n_down` of
/// `{{ project.get_n_down }}`. Templates and generated pages can be megabytes of repeated words, so
/// each word is a slice of its file.
fn template_words(files: &BTreeMap<String, String>) -> impl Iterator<Item = &str> {
    files
        .iter()
        .filter(|(path, _)| TEMPLATE_SUFFIXES.iter().any(|suffix| path.ends_with(suffix)))
        .flat_map(|(_, text)| words(text))
}

/// The words of `text`: a word starts with a letter or an underscore; digits only continue it.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter_map(|run| run.find(|c: char| c.is_ascii_alphabetic() || c == '_').map(|start| &run[start..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::RuleCapability;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, Span};

    type Summaries = BTreeMap<String, FileSummary>;

    fn symbol(name: &str, kind: &str, detail: &str) -> Symbol {
        let span = Span::new(2, 3, 2, 4, 0, 1).expect("span");
        Symbol { name: name.to_owned(), span, kind: kind.to_owned(), detail: detail.to_owned() }
    }

    /// A file that declares `declared` as (name, kind, detail) and reads `used`.
    fn file(path: &str, declared: &[(&str, &str, &str)], used: &[&str]) -> (String, FileSummary) {
        let declared = declared.iter().map(|(name, kind, detail)| symbol(name, kind, detail)).collect();
        let mut summary = FileSummary::declarations(path, Vec::new(), Vec::new(), declared);
        summary.used_names = used.iter().map(|name| (*name).to_owned()).collect();
        (path.to_owned(), summary)
    }

    /// The findings of `rule_id` as `path:name:certainty`.
    fn reported(rule_id: &str, files: Vec<(String, FileSummary)>) -> Vec<String> {
        let language = if rule_id.starts_with("ward:swift/") { AnalysisLanguage::Swift } else { AnalysisLanguage::Python };
        let rule = RuleDefinition::new(rule_id, [language], RuleCapability::Symbols, AnalysisSeverity::Warning, "").expect("rule");
        let summaries: Summaries = files.into_iter().collect();
        findings(&[&rule], &summaries, &BTreeMap::new())
            .iter()
            .map(|found| {
                let name = found.message().split('\'').nth(1).unwrap_or_default().to_owned();
                format!("{}:{name}:{:?}", found.file().unwrap_or_default(), found.certainty())
            })
            .collect()
    }

    #[test]
    fn a_python_rule_reports_only_the_unused_unexempt_definitions_of_its_kind() {
        let declared = [
            ("orphan", "function", ""),
            ("used_fn", "function", ""),
            ("Orphan", "class", ""),
            ("main", "function", ""),
            ("test_it", "function", ""),
            ("__call__", "function", ""),
            ("_value_", "function", ""),
        ];
        let files = vec![file("app/a.py", &declared, &["used_fn"])];
        assert_eq!(reported("ward:python/unused-function", files), ["app/a.py:orphan:High"]);
    }

    #[test]
    fn a_template_word_starts_with_a_letter_or_an_underscore() {
        let found: Vec<&str> = words("{{ project.get_n_down }} 12px 007 _a1 año").collect();
        assert_eq!(found, ["project", "get_n_down", "px", "_a1", "a", "o"]);
    }

    #[test]
    fn a_swift_rule_has_no_python_exemptions() {
        let declared = [("main", "function", ""), ("test_it", "function", "")];
        let files = vec![file("Sources/A.swift", &declared, &[])];
        assert_eq!(reported("ward:swift/unused-declaration", files), ["Sources/A.swift:main:High", "Sources/A.swift:test_it:High"]);
    }

    #[test]
    fn a_class_that_derives_from_a_test_case_directly_or_through_another_class_is_found_by_a_runner() {
        let first = file("a.py", &[("Child", "class", "bases:Base"), ("Plain", "class", "bases:object")], &[]);
        let second = file(
            "b.py",
            &[("Base", "class", "bases:unittest.TestCase"), ("Free", "class", ""), ("helper", "function", "bases:unittest.TestCase")],
            &[],
        );
        assert_eq!(reported("ward:python/unused-class", vec![first, second]), ["a.py:Plain:High", "b.py:Free:High"]);
    }

    #[test]
    fn an_attribute_of_an_object_a_library_supplied_is_read_by_that_library() {
        let declared = [
            ("lib_owned", "attribute", "imported:requests"),
            ("project_owned", "attribute", "imported:foo"),
            ("unknown_owner", "attribute", "foreign"),
            ("plain", "attribute", ""),
        ];
        let files = vec![file("foo.py", &[], &[]), file("x.py", &declared, &[])];
        assert_eq!(
            reported("ward:python/unused-attribute", files),
            ["x.py:project_owned:Low", "x.py:unknown_owner:Low", "x.py:plain:High"]
        );
    }

    #[test]
    fn a_finding_in_a_tests_folder_is_low_certainty_whatever_the_definition() {
        let files = vec![file("src/tests/helper.py", &[("orphan", "function", "")], &[]), file("src/helper.py", &[("lonely", "function", "")], &[])];
        assert_eq!(reported("ward:python/unused-function", files), ["src/helper.py:lonely:High", "src/tests/helper.py:orphan:Low"]);
    }
}
