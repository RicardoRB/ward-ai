//! Drops the findings that Rust source declares acceptable. An `allow` or `expect` attribute names
//! a lint, and it hides the findings of the Ward rule with that name (the lint's last path
//! segment, with `_` for `-`) on the item that carries it, or on the whole module or file for an
//! inner attribute. Test code (`#[cfg(test)]` items, also as a term of `cfg(all(..))`, `#[test]`
//! functions, `tests.rs` files and files under a `tests` directory) is exempt from the rules that
//! panic, print, index, glob-import, forget values or use unsafe code on purpose there, from the safety documentation and the `Default` of a `pub`
//! item that no crate can use, and from the command and path injection
//! rules: a test runs the programs and reads the files that it names itself. What is test code is
//! decided by `test_code`, which the lints and the report scope share.
use super::test_code;
use super::test_modules;
use super::trees::text;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, ProjectHides, SuppressionDeclared};

static STRING: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r#""(?:\\.|[^"\\])*""#));
static LEVEL: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r"^#!?\[(?:allow|expect)\((.*)\)\]$"));
static CFG_ATTR: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r"^#!?\[cfg_attr\((.*)\)\]$"));
/// The lint of the output that a program file, a build script, an example or a binary, writes as its job.
const PROGRAM_EXEMPT: [&str; 1] = ["print_stdout"];
const PROGRAM_DIRECTORIES: [&str; 2] = ["examples", "bin"];
const PROGRAM_FILES: [&str; 2] = ["build.rs", "main.rs"];
/// The rules that leave test code out, so that a file which only its parent declares as test code
/// is left out too.
const TEST_EXEMPT: [&str; 26] = [
    "unsafe_code",
    "missing_safety_doc",
    "new_without_default",
    "mem_forget",
    "unwrap_used",
    "expect_used",
    "panic",
    "dbg_macro",
    "print_stdout",
    "print_stderr",
    "unnecessary_debug_formatting",
    "indexing_slicing",
    "wildcard_imports",
    "command_injection",
    "path_injection",
    "magic_number",
    "similar_names",
    "single_call_fn",
    "boolean_flag_parameter",
    "missing_errors_doc",
    "missing_panics_doc",
    "inline_modules",
    "missing_docs_in_private_items",
    "must_use_candidate",
    "panic_in_result_fn",
    "unwrap_in_result",
];

/// The rule about tests outside a test module. Every finding of it sits in a test function, so
/// the exemptions above would hide them all: only the file it sits in can leave it out.
const OUTSIDE_TEST_MODULE: &str = "tests_outside_test_module";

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

    fn is_test_code(&self, span: &Span) -> bool {
        self.test_file
            || self
                .regions
                .iter()
                .any(|r| r.test && r.start <= span.start_offset() && span.end_offset() <= r.end)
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
        let test_file = test_code::is_test_path(unit.path());
        let program_file = parts.iter().any(|part| PROGRAM_DIRECTORIES.contains(part))
            || parts.last().is_some_and(|last| PROGRAM_FILES.contains(last));
        Box::new(Declared {
            regions,
            test_file,
            program_file,
        })
    }

    fn project(&self, units: &[SourceUnit]) -> ProjectHides {
        let files = test_modules::files(units);
        Box::new(move |finding: &AnalysisFinding| {
            let lint = lint(finding.rule_id());
            finding.file().is_some_and(|file| {
                let declared = files.contains(file);
                declared && TEST_EXEMPT.contains(&lint.as_str())
                    || lint == OUTSIDE_TEST_MODULE && (declared || test_code::is_integration_test_path(file))
            })
        })
    }

    fn project_test_code(&self, units: &[SourceUnit]) -> ProjectHides {
        let files = test_modules::files(units);
        Box::new(move |finding: &AnalysisFinding| {
            finding.file().is_some_and(|file| {
                files.contains(file) || test_code::is_non_production_path(file)
            })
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
    if !attributes.is_empty() || test_code::is_tests_module(node) {
        let mut region = region(&node.span, &attributes);
        region.test |= test_code::is_tests_module(node);
        regions.push(region);
    }
    node.children.iter().for_each(|child| collect(child, regions));
}

fn region(span: &Span, attributes: &[String]) -> Region {
    let mut lints = BTreeSet::new();
    let mut test = false;
    for attribute in attributes {
        lints.extend(lints_of(attribute));
        test |= test_code::is_test_attribute(attribute);
    }
    Region {
        start: span.start_offset(),
        end: span.end_offset(),
        lints,
        test,
    }
}

/// The attributes `attribute` stands for: the ones a `cfg_attr` applies when its condition holds, written as outer
/// attributes, or the attribute itself. shortcut: the condition is not evaluated, so a conditional `allow` hides in
/// every configuration; upgrade with the cfg the facts were loaded under.
fn applied(attribute: &str) -> Vec<String> {
    let Some(conditional) = CFG_ATTR.captures(attribute) else {
        return vec![attribute.to_owned()];
    };
    test_code::top_level_terms(&conditional[1]).into_iter().skip(1).map(|each| format!("#[{each}]")).collect()
}

/// The last path segments of the lints that `attribute` allows or expects, if it does.
fn lints_of(attribute: &str) -> BTreeSet<String> {
    let blanked = STRING.replace_all(attribute, "\"\"");
    applied(&blanked)
        .iter()
        .filter_map(|each| LEVEL.captures(each).map(|level| level[1].to_owned()))
        .flat_map(|list| list.split(',').map(str::to_owned).collect::<Vec<_>>())
        .filter(|entry| !entry.contains('='))
        .map(|entry| entry[entry.rfind(':').map_or(0, |colon| colon + 1)..].trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Declared, RustSuppression, lints_of};
    use ward_analysis_api::domain::ir::{
        AnalysisFinding, AnalysisLanguage, AnalysisSeverity, FindingDetail, SourceUnit, Span,
    };
    use ward_analysis_api::domain::port::{FindingSuppression, SuppressionDeclared};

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

    #[test]
    fn a_pub_unsafe_function_of_a_test_file_needs_no_safety_section() {
        let span = Span::new(1, 1, 1, 2, 0, 1).expect("span");
        let test_file = Declared { regions: vec![], test_file: true, program_file: false };
        let library = Declared { regions: vec![], test_file: false, program_file: false };
        assert!(test_file.hides("ward:rust/missing-safety-doc", &span));
        assert!(!library.hides("ward:rust/missing-safety-doc", &span));
        assert!(test_file.hides("ward:rust/new-without-default", &span));
        assert!(!library.hides("ward:rust/new-without-default", &span));
    }

    #[test]
    fn reads_the_lints_of_an_allow_and_of_a_conditional_allow() {
        let lints: Vec<String> =
            lints_of("#[allow(clippy::unwrap_used,dead_code,reason=\"a,b\")]").into_iter().collect();
        assert_eq!(lints, ["dead_code", "unwrap_used"]);
        let conditional: Vec<String> =
            lints_of("#![cfg_attr(any(not(feature=\"full\"),loom),allow(unused_imports,dead_code))]").into_iter().collect();
        assert_eq!(conditional, ["dead_code", "unused_imports"]);
        assert!(lints_of("#[cfg_attr(docsrs,doc(cfg(unix)))]").is_empty());
    }
}
