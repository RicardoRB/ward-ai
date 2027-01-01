//! The unused-definition rules of Python and Swift, over the summaries of the whole project. A definition is unused
//! only if no file spells its name, so the rules need every summary and run once per run.
//!
//! shortcut: the checks are by name and by file name, with no entry-point tables, so a
//! definition reached only through a packaging entry point is reported; upgrade by reading
//! `pyproject.toml` entry points. A function or attribute that a whole string literal names counts
//! as loaded by it.

use super::owners::{Owners, PYTHON_SUFFIX};
use crate::domain::rule::RuleDefinition;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, Certainty, FileSummary, FindingDetail, Symbol,
};

const DUNDER: &str = "__";
const TEST_PREFIX: &str = "test";
const ENTRY_FUNCTION: &str = "main";
// The bases of a class with their dotted names after the prefix.
const CLASS_BASES: &str = "bases:";
// A name that a string literal gives to a loader, an entry among the used names of a Python summary.
const STRING_NAME: &str = "string:";
// An attribute that a string literal spells as `self.<name>`, an entry among the same names.
const SELF_STRING_NAME: &str = "self-string:";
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
    /// The names that the Python files no rule analyses use.
    compiled: &'a HashSet<&'a str>,
    assigned: HashSet<&'a str>,
    conformance: HashSet<&'a str>,
    test_cases: BTreeSet<String>,
    owners: Owners<'a>,
}

/// The findings of the unused-definition `rules` over `summaries`; the words of the template files
/// count as used names, since a template reads the members of the objects it renders by name; so
/// do the names of `compiled` for the Python rules.
pub(super) fn findings<'a>(
    rules: &[&RuleDefinition],
    summaries: &'a BTreeMap<String, FileSummary>,
    files: &'a BTreeMap<String, String>,
    compiled: &'a HashSet<&'a str>,
) -> Vec<AnalysisFinding> {
    // The names of the whole project are many and are only looked up, so the sets borrow them.
    let used: HashSet<&'a str> = summaries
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
        owners: Owners::new(summaries, &used),
        used,
        compiled,
        assigned,
        conformance,
        test_cases: test_cases(summaries),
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
                        && !(matches!(strategy, Strategy::Python) && names.compiled.contains(symbol.name.as_str()))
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

/// Whether something else than a spelled name reads `symbol`: a test runner finds a class that
/// derives from a test case class, a loader resolves a function or attribute from a string, the
/// attribute of an object that is not the project's may be read by whoever owns it, a builtin base
/// reads some attributes of its subclasses, and the project
/// itself may read every attribute of an object by name at run time.
fn found_elsewhere(symbol: &Symbol, names: &Names) -> bool {
    match symbol.kind.as_str() {
        "class" => names.test_cases.contains(&symbol.name),
        "function" => loaded_by_string(&symbol.name, names),
        "attribute" => {
            loaded_by_string(&symbol.name, names)
                || spelled_on_self(&symbol.name, names)
                || !names.owners.owns(&symbol.detail)
                || names.owners.exceptions.base_reads(&names.owners, &symbol.name, &symbol.detail)
                || names.owners.reads_by_name(&symbol.detail)
        }
        _ => false,
    }
}

fn loaded_by_string(name: &str, names: &Names) -> bool {
    names.used.contains(format!("{STRING_NAME}{name}").as_str())
}

fn spelled_on_self(name: &str, names: &Names) -> bool {
    names.used.contains(format!("{SELF_STRING_NAME}{name}").as_str())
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
    Some(if uncertain { found.with_certainty(Certainty::Low) } else { found })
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
        findings(&[&rule], &summaries, &BTreeMap::new(), &HashSet::new())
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
    fn a_self_attribute_that_a_string_spells_is_read_but_a_function_of_that_name_is_not() {
        let declared = [("start", "attribute", "self:Span"), ("stop", "attribute", "self:Span"), ("start", "function", "")];
        let files = vec![file("a.py", &declared, &[]), file("b.py", &[], &["self-string:start"])];
        assert_eq!(reported("ward:python/unused-attribute", files.clone()), ["a.py:stop:High"]);
        assert_eq!(reported("ward:python/unused-function", files), ["a.py:start:High"]);
    }

    #[test]
    fn an_attribute_of_a_foreign_object_is_reported_when_the_project_owns_the_object() {
        let classes = file(
            "app/models.py",
            &[],
            &[
                "class:Settings=",
                "class:Child=Settings,Generic",
                "class:Row=app.models.Settings,sqlalchemy.Base",
                "class:Grand=Row",
                "class:Color=enum.Enum",
                "class:Wrapped=?",
            ],
        );
        let declared = [
            ("on_class", "attribute", "ref:Settings"),
            ("on_instance", "attribute", "owner:app.models.Child"),
            ("on_relative", "attribute", "owner:.models.Settings"),
            ("on_enum", "attribute", "owner:Color"),
            ("on_module", "attribute", "import:app.models"),
            ("on_imported_class", "attribute", "import:app.models.Settings"),
            ("under_library_base", "attribute", "owner:Row"),
            ("under_library_grandparent", "attribute", "owner:Grand"),
            ("under_unnamed_base", "attribute", "owner:Wrapped"),
            ("on_library_type", "attribute", "owner:sqlite3.Connection"),
            ("same_name_as_library_class", "attribute", "owner:vendor.Settings"),
            ("on_imported_instance", "attribute", "import:app.models.current"),
            ("on_bare_variable", "attribute", "ref:config"),
        ];
        let files = vec![classes, file("app/use.py", &declared, &[])];
        assert_eq!(
            reported("ward:python/unused-attribute", files),
            ["on_class", "on_instance", "on_relative", "on_enum", "on_module", "on_imported_class"].map(|name| format!("app/use.py:{name}:High"))
        );
    }

    #[test]
    fn a_name_a_string_gives_to_a_loader_uses_a_function_and_an_attribute_but_no_class() {
        let declared = [("make_worker", "function", ""), ("hook", "attribute", ""), ("Worker", "class", "")];
        let files = vec![file("a.py", &declared, &[]), file("b.py", &[], &["string:make_worker", "string:hook", "string:Worker"])];
        assert_eq!(reported("ward:python/unused-function", files.clone()), Vec::<String>::new());
        assert_eq!(reported("ward:python/unused-attribute", files.clone()), Vec::<String>::new());
        assert_eq!(reported("ward:python/unused-class", files), ["a.py:Worker:High"]);
    }

    #[test]
    fn a_finding_in_a_tests_folder_is_low_certainty_whatever_the_definition() {
        let files = vec![file("src/tests/helper.py", &[("orphan", "function", "")], &[]), file("src/helper.py", &[("lonely", "function", "")], &[])];
        assert_eq!(reported("ward:python/unused-function", files), ["src/helper.py:lonely:High", "src/tests/helper.py:orphan:Low"]);
    }

    #[test]
    fn a_class_that_derives_from_a_builtin_type_owns_its_attributes_unless_the_type_or_a_library_reads_them() {
        let project = vec![
            file(
                "app/models.py",
                &[],
                &[
                    "class:Color=str,enum.Enum",
                    "class:Cache=dict",
                    "class:Boom=Exception",
                    "class:Deeper=Boom",
                    "class:Halt=BaseException",
                    "class:Row=str,vendor.Base",
                    "class:Wrong=ValueError",
                    "class:Plain=",
                ],
            ),
            file("app/state.py", &[], &["instance:current=Deeper"]),
        ];
        let owners = [
            ("on_str", "owner:Color"),
            ("on_dict", "ref:Cache"),
            ("on_exception", "owner:Boom"),
            ("args", "owner:Deeper"),
            ("args", "ref:Halt"),
            ("args", "self:Boom"),
            ("args", "import:app.state.current"),
            ("args", "owner:Plain"),
            ("args", "self:Cache"),
            ("under_library", "owner:Row"),
            ("under_other_exception", "owner:Wrong"),
        ];
        assert_eq!(reported_attributes(&owners, project), ["on_str", "on_dict", "on_exception", "args", "args"]);
    }

    #[test]
    fn a_project_class_named_as_a_builtin_keeps_its_own_bases() {
        let project = vec![file("app/models.py", &[], &["class:list=vendor.Base", "class:Exception=", "class:Queue=list", "class:Fault=Exception"])];
        let owners = [("under_project_list", "owner:Queue"), ("args", "owner:Fault")];
        assert_eq!(reported_attributes(&owners, project), ["args"]);
    }

    /// The names of the attributes of `app/use.py` that are reported as unused, one attribute for
    /// each (name, detail) of `owners`, with `project` as the other files.
    fn reported_attributes(owners: &[(&str, &str)], mut project: Vec<(String, FileSummary)>) -> Vec<String> {
        let declared: Vec<_> = owners.iter().map(|(name, detail)| (*name, "attribute", *detail)).collect();
        project.push(file("app/use.py", &declared, &[]));
        reported("ward:python/unused-attribute", project)
            .iter()
            .map(|found| found.split(':').nth(1).unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn a_module_under_a_source_root_is_named_by_any_contiguous_run_of_its_path() {
        let project = vec![file("src/shop/web/views.py", &[], &[]), file("src/shop/web/__init__.py", &[], &[])];
        let owners = [
            ("on_module", "import:shop.web.views"),
            ("on_package", "import:shop.web"),
            ("on_inner_run", "import:web.views"),
            ("from_root", "import:src.shop.web"),
            ("skips_a_folder", "import:shop.views"),
            ("part_of_a_folder_name", "import:shop.we"),
            ("part_of_the_first_name", "import:sho.web"),
            ("relative_module", "import:.web.views"),
            ("only_dots", "import:."),
        ];
        assert_eq!(reported_attributes(&owners, project), ["on_module", "on_package", "on_inner_run", "from_root", "relative_module"]);
    }

    #[test]
    fn an_imported_instance_is_owned_when_every_instance_it_can_name_is_of_a_project_class() {
        let project = vec![
            file("src/shop/models.py", &[], &["class:Settings=", "class:Remote=vendor.Client"]),
            file("src/shop/state/store.py", &[], &["instance:current=Settings", "instance:db=sqlite3.Connection"]),
            file("src/shop/plugins/__init__.py", &[], &["instance:registry=Settings"]),
            file("src/first/conf.py", &[], &["instance:shared=Settings"]),
            file("src/second/conf.py", &[], &["instance:shared=Remote"]),
            file("__init__.py", &[], &["instance:root=Settings"]),
        ];
        let owners = [
            ("nested", "import:shop.state.store.current"),
            ("short_run", "import:store.current"),
            ("in_package_file", "import:shop.plugins.registry"),
            ("package_file_by_name", "import:shop.plugins.__init__.registry"),
            ("relative_name_only", "import:.current"),
            ("one_of_two_named", "import:first.conf.shared"),
            ("either_of_two", "import:conf.shared"),
            ("either_relative", "import:.shared"),
            ("of_a_library_type", "import:shop.state.store.db"),
            ("skips_a_folder", "import:shop.store.current"),
            ("part_of_a_folder_name", "import:state.tore.current"),
            ("in_the_root_package", "import:.root"),
            ("no_such_instance", "import:shop.state.store.missing"),
        ];
        assert_eq!(
            reported_attributes(&owners, project),
            ["nested", "short_run", "in_package_file", "relative_name_only", "one_of_two_named", "in_the_root_package"]
        );
    }

    #[test]
    fn a_class_reads_its_own_attributes_unless_a_library_class_is_above_it() {
        let project = vec![
            file(
                "app/models.py",
                &[],
                &[
                    "class:Ping=Pong",
                    "class:Pong=Ping",
                    "class:Tick=Tock",
                    "class:Tock=Tick,vendor.Base",
                    "class:Top=vendor.Base",
                    "class:Middle=Top",
                    "class:Leaf=Middle",
                    "class:Twin=",
                    "class:Heir=Twin",
                    "class:Selfish=Selfish",
                ],
            ),
            file("app/other.py", &[], &["class:Twin=vendor.Base"]),
        ];
        let owners = [
            ("in_a_cycle", "owner:Ping"),
            ("in_a_cycle_too", "owner:Pong"),
            ("cycle_below_library", "owner:Tick"),
            ("cycle_with_library", "owner:Tock"),
            ("under_library", "owner:Top"),
            ("two_below_library", "owner:Middle"),
            ("three_below_library", "owner:Leaf"),
            ("one_of_two_classes_is_a_library_one", "owner:Twin"),
            ("below_such_a_name", "owner:Heir"),
            ("its_own_base", "ref:Selfish"),
        ];
        assert_eq!(reported_attributes(&owners, project), ["in_a_cycle", "in_a_cycle_too", "its_own_base"]);
    }

    /// The reads of `detail` entries of one file over the classes of `app/models.py`.
    fn reading(entries: &[&str]) -> Vec<(String, FileSummary)> {
        let classes = ["class:Base=", "class:Middle=Base,Mixin", "class:Mixin=", "class:Leaf=Middle", "class:Sibling=Base", "class:Other="];
        vec![file("app/models.py", &[], &classes), file("app/state.py", &[], &["instance:current=Leaf"]), file("app/reads.py", &[], entries)]
    }

    const CLASS_STORES: [(&str, &str); 6] = [
        ("on_base", "self:Base"),
        ("on_middle", "owner:app.models.Middle"),
        ("on_mixin", "self:Mixin"),
        ("on_leaf", "owner:Leaf"),
        ("on_sibling", "self:Sibling"),
        ("on_other", "self:Other"),
    ];

    #[test]
    fn a_read_of_an_object_covers_every_class_that_can_be_part_of_it_and_no_sibling() {
        let middle = reading(&["reads:own:self:Middle"]);
        assert_eq!(reported_attributes(&CLASS_STORES, middle), ["on_sibling", "on_other"]);
        let sibling = reading(&["reads:own:owner:.models.Sibling"]);
        assert_eq!(reported_attributes(&CLASS_STORES, sibling), ["on_middle", "on_mixin", "on_leaf", "on_other"]);
        let library = reading(&["reads:own:owner:vendor.Middle", "reads:own:owner:make"]);
        assert_eq!(reported_attributes(&CLASS_STORES, library).len(), CLASS_STORES.len());
    }

    #[test]
    fn a_read_through_classes_whose_bases_form_a_cycle_ends() {
        let project = vec![file("app/models.py", &[], &["class:Ping=Pong", "class:Pong=Ping", "reads:own:self:Ping"])];
        assert_eq!(reported_attributes(&[("on_ping", "self:Ping"), ("on_pong", "self:Pong")], project), Vec::<String>::new());
    }

    #[test]
    fn a_read_of_an_imported_instance_covers_its_classes() {
        let read = reading(&["reads:own:import:app.state.current"]);
        let owners = [("set_on_it", "import:state.current"), ("on_leaf", "owner:Leaf"), ("on_other", "owner:Other")];
        assert_eq!(reported_attributes(&owners, read), ["on_other"]);
    }

    #[test]
    fn a_namespace_of_an_instance_does_not_show_what_its_class_holds() {
        let owners = [("on_instance", "owner:Other"), ("on_self", "self:Other"), ("on_class", "ref:Other"), ("on_cls", "cls:Other")];
        let instance = reading(&["reads:own:owner:Other"]);
        assert_eq!(reported_attributes(&owners, instance), ["on_class", "on_cls"]);
        let by_name = reading(&["reads:all:self:Other"]);
        assert_eq!(reported_attributes(&owners, by_name), Vec::<String>::new());
        let class = reading(&["reads:own:import:app.models.Other"]);
        assert_eq!(reported_attributes(&owners, class), ["on_instance", "on_self"]);
    }

    #[test]
    fn a_read_of_a_module_covers_what_is_set_on_it_however_it_is_imported() {
        let modules = || vec![file("src/shop/state.py", &[], &[]), file("src/shop/conf/__init__.py", &[], &[])];
        let owners = [("on_state", "import:shop.state"), ("on_conf", "import:.conf")];
        let with = |path: &str, entry: &str| {
            let mut project = modules();
            project.push(file(path, &[], &[entry]));
            project
        };
        assert_eq!(reported_attributes(&owners, with("src/reads.py", "reads:own:import:.state")), ["on_conf"]);
        assert_eq!(reported_attributes(&owners, with("src/reads.py", "reads:all:import:src.shop.conf")), ["on_state"]);
        assert_eq!(reported_attributes(&owners, with("src/shop/conf/__init__.py", "reads:own:globals")), ["on_state"]);
        assert_eq!(reported_attributes(&owners, with("src/reads.py", "reads:own:import:vendor.state")), ["on_state", "on_conf"]);
    }

    #[test]
    fn a_module_that_reads_its_own_globals_covers_only_imports_that_end_its_path() {
        let owners = [("on_state", "import:shop.state"), ("on_short", "import:.state")];
        let reading = |path: &str, entry: &str| {
            let mut project = vec![file("shop/state.py", &[], &[]), file("state.py", &[], &[]), file("__init__.py", &[], &[])];
            project.push(file(path, &[], &[entry]));
            reported_attributes(&owners, project)
        };
        assert_eq!(reading("state.py", "reads:own:globals"), ["on_state"]);
        assert_eq!(reading("shop/state.py", "reads:own:globals"), Vec::<String>::new());
        assert_eq!(reading("__init__.py", "reads:own:globals"), ["on_state", "on_short"]);
        assert_eq!(reading("reads.py", "reads:own:import:."), ["on_state", "on_short"]);
    }
}
