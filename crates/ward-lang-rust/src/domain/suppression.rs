//! Drops the findings that Rust source declares acceptable. An `allow` or `expect` attribute names
//! a lint, and it hides the findings of the Ward rule with that name (the lint's last path
//! segment, with `_` for `-`) on the item that carries it, or on the whole module or file for an
//! inner attribute. Test code (`#[cfg(test)]` items, also as a term of `cfg(all(..))`, `#[test]`
//! functions, `tests.rs` files and files under a `tests` directory) is exempt from the rules that
//! panic, print, index, glob-import, forget values or use unsafe code on purpose there, and from the command and path injection
//! rules: a test runs the programs and reads the files that it names itself.
use super::test_modules;
use super::trees::{child, name, text};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, ProjectHides, SuppressionDeclared};

static STRING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""(?:\\.|[^"\\])*""#).expect("string pattern"));
static LEVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#!?\[(?:allow|expect)\((.*)\)\]$").expect("level pattern"));
static TEST_ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^#\[(?:cfg\(test\)|(?:[A-Za-z_][A-Za-z_0-9]*::)*test(?:\(.*\))?)\]$")
        .expect("test pattern")
});
static CFG_ALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#\[cfg\(\s*all\((.*)\)\s*\)\]$").expect("cfg pattern"));
const TESTS_DIRECTORY: &str = "tests";
const TESTS_FILE: &str = "tests.rs";
/// The lint of the output that a program file, a build script, an example or a binary, writes as its job.
const PROGRAM_EXEMPT: [&str; 1] = ["print_stdout"];
const PROGRAM_DIRECTORIES: [&str; 2] = ["examples", "bin"];
const PROGRAM_FILES: [&str; 2] = ["build.rs", "main.rs"];
const TEST_EXEMPT: [&str; 12] = [
    "unsafe_code",
    "mem_forget",
    "unwrap_used",
    "expect_used",
    "panic",
    "dbg_macro",
    "print_stdout",
    "print_stderr",
    "indexing_slicing",
    "wildcard_imports",
    "command_injection",
    "path_injection",
];

/// The suppression of Rust files.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustSuppression;

fn lint(rule_id: &str) -> String {
    rule_id[rule_id.rfind('/').map_or(0, |slash| slash + 1)..].replace('-', "_")
}

/// The region that one attribute list covers, with the lints it allows and whether it is test.
struct Region {
    start: usize,
    end: usize,
    lints: BTreeSet<String>,
    test: bool,
}

struct Declared {
    regions: Vec<Region>,
    test_file: bool,
    program_file: bool,
}

impl SuppressionDeclared for Declared {
    fn hides(&self, rule_id: &str, span: &Span) -> bool {
        let lint = lint(rule_id);
        let exempt = TEST_EXEMPT.contains(&lint.as_str());
        (exempt && self.test_file)
            || (self.program_file && PROGRAM_EXEMPT.contains(&lint.as_str()))
            || self
                .regions
                .iter()
                .filter(|r| r.start <= span.start_offset() && span.end_offset() <= r.end)
                .any(|r| r.lints.contains(&lint) || exempt && r.test)
    }
}

impl FindingSuppression for RustSuppression {
    fn read(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        let mut regions = Vec::new();
        collect(tree, &mut regions);
        let parts: Vec<&str> = unit.path().split(['/', '\\']).collect();
        // shortcut: a tests.rs file is read as the module of a #[cfg(test)] mod tests; declared in
        // its parent, which this file cannot see; upgrade when a tests.rs that is not a test is
        // reported.
        let test_file = parts.contains(&TESTS_DIRECTORY) || parts.last() == Some(&TESTS_FILE);
        let program_file = parts.iter().any(|part| PROGRAM_DIRECTORIES.contains(part))
            || parts.last().is_some_and(|last| PROGRAM_FILES.contains(last));
        Box::new(Declared { regions, test_file, program_file })
    }

    fn project(&self, units: &[SourceUnit]) -> ProjectHides {
        let files = test_modules::files(units);
        Box::new(move |finding: &AnalysisFinding| {
            finding.file().is_some_and(|file| files.contains(file))
                && TEST_EXEMPT.contains(&lint(finding.rule_id()).as_str())
        })
    }
}

fn collect(node: &SyntaxNode, regions: &mut Vec<Region>) {
    let attributes: Vec<String> = node
        .children
        .iter()
        .filter(|child| child.kind == "outerAttribute" || child.kind == "innerAttribute")
        .map(text)
        .collect();
    if !attributes.is_empty() || is_tests_module(node) {
        let mut region = region(&node.span, &attributes);
        region.test |= is_tests_module(node);
        regions.push(region);
    }
    node.children.iter().for_each(|child| collect(child, regions));
}

/// An item that is a module named `tests`, such as one gated by `cfg(any(test, fuzzing))`.
fn is_tests_module(node: &SyntaxNode) -> bool {
    node.kind == "item"
        && child(node, "visItem")
            .and_then(|vis| child(vis, "module"))
            .and_then(|module| child(module, "identifier"))
            .is_some_and(|identifier| name(identifier) == "tests")
}

fn region(span: &Span, attributes: &[String]) -> Region {
    let mut lints = BTreeSet::new();
    let mut test = false;
    for attribute in attributes {
        lints.extend(lints_of(attribute));
        test |= TEST_ATTRIBUTE.is_match(attribute) || test_only_all(attribute);
    }
    Region {
        start: span.start_offset(),
        end: span.end_offset(),
        lints,
        test,
    }
}

/// Whether `attribute` is `#[cfg(all(..))]` with `test` as one of its terms.
fn test_only_all(attribute: &str) -> bool {
    let Some(all) = CFG_ALL.captures(attribute) else {
        return false;
    };
    let list = &all[1];
    let mut terms = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in list.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                terms.push(list[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    terms.push(list[start..].trim());
    terms.contains(&"test")
}

/// The last path segments of the lints that `attribute` allows or expects, if it does.
fn lints_of(attribute: &str) -> BTreeSet<String> {
    let blanked = STRING.replace_all(attribute, "\"\"");
    let Some(level) = LEVEL.captures(&blanked) else {
        return BTreeSet::new();
    };
    level[1]
        .split(',')
        .filter(|entry| !entry.contains('='))
        .map(|entry| entry[entry.rfind(':').map_or(0, |colon| colon + 1)..].trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{RustSuppression, lints_of, test_only_all};
    use ward_analysis_api::domain::ir::{
        AnalysisFinding, AnalysisLanguage, AnalysisSeverity, FindingDetail, SourceUnit,
    };
    use ward_analysis_api::domain::port::FindingSuppression;

    fn finding(rule: &str, file: &str) -> AnalysisFinding {
        let detail = FindingDetail {
            rule_id: rule.to_owned(),
            severity: AnalysisSeverity::Error,
            message: "m".to_owned(),
        };
        AnalysisFinding::new(detail, Some(file.to_owned()), Some((1, 1))).expect("finding")
    }

    #[test]
    fn a_file_that_a_cfg_test_module_declares_is_exempt_only_from_the_test_rules() {
        let lib = "#[cfg(test)]\nmod testutil;\nmod real;";
        let units = [SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, lib).expect("unit")];
        let hides = RustSuppression.project(&units);
        assert!(hides(&finding("ward:rust/unwrap-used", "src/testutil.rs")));
        assert!(!hides(&finding("ward:rust/unwrap-used", "src/real.rs")));
        assert!(!hides(&finding("ward:rust/too-many-lines", "src/testutil.rs")));
    }

    fn hidden(path: &str, rule: &str, source: &str) -> bool {
        use ward_analysis_api::domain::port::LanguageFrontend;
        let unit = SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit");
        let tree = ward_frontend::infrastructure::rust::RustFrontend.parse(&unit).tree;
        RustSuppression.read(&unit, &tree).hides(rule, &tree.span)
    }

    #[test]
    fn printing_is_the_job_of_a_build_script_an_example_a_binary_and_a_tests_module() {
        let print = "ward:rust/print-stdout";
        assert!(hidden("build.rs", print, "fn main() {}"));
        assert!(hidden("crates/x/examples/run.rs", print, "fn main() {}"));
        assert!(hidden("src/bin/tool.rs", print, "fn main() {}"));
        assert!(!hidden("src/lib.rs", print, "fn f() {}"));
        assert!(!hidden("build.rs", "ward:rust/unwrap-used", "fn main() {}"));
        assert!(hidden("src/lib.rs", "ward:rust/wildcard-imports", "pub(crate) mod tests { use super::*; }"));
        assert!(!hidden("src/lib.rs", "ward:rust/wildcard-imports", "pub(crate) mod other { use super::*; }"));
    }

    #[test]
    fn reads_the_lints_of_an_allow_and_the_test_term_of_cfg_all() {
        let lints: Vec<String> =
            lints_of("#[allow(clippy::unwrap_used,dead_code,reason=\"a,b\")]").into_iter().collect();
        assert_eq!(lints, ["dead_code", "unwrap_used"]);
        assert!(test_only_all("#[cfg(all(unix,test))]"));
        assert!(!test_only_all("#[cfg(all(unix,not(test)))]"));
        assert!(!test_only_all("#[cfg(all(any(x,test,y)))]"));
    }
}
