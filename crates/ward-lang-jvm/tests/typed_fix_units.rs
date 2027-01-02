//! Typed checks whose fixtures gained passing cases: each must still report its violating fixture
//! and now spare the new passing cases, with the type facts of the fixture (#1079).

#[path = "common/fixtures.rs"]
mod fixtures;

use fixtures::{assert_typed, fixture};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_jvm::domain::checks::switches::enum_switch;
use ward_lang_jvm::domain::checks::strings::format_constants;
use ward_lang_jvm::domain::checks::strings::format_string::format_string;
use ward_lang_jvm::domain::checks::expressions::operands::{BinaryRule, Range, Skips, binary_operand_type};
use ward_lang_jvm::domain::checks::nullness::null_flow::{NullDataflowCheck, Pattern};
use ward_lang_jvm::domain::checks::calls::call_match::{CallContext, Criteria, Exempt, finder};
use ward_lang_jvm::domain::checks::finder_checks::TypedFind;
use ward_lang_jvm::domain::checks::calls::result_checks::vararg_primitive_array;

/// The finder of the calls that ignore their result, on `declaring_types` and `names`.
fn ignored_calls(declaring_types: BTreeSet<String>, names: BTreeSet<String>, exempt: Exempt) -> TypedFind {
    finder(
        Criteria {
            declaring_types,
            names,
            receiver_types: BTreeSet::new(),
            receiver_array: false,
            text: JavaRegex::new("").expect("pattern").into(),
            spaced_text: JavaRegex::new("").expect("pattern").into(),
            ignored: true,
            argument_types: BTreeSet::new(),
            any_argument_types: BTreeSet::new(),
            argument_primitive_array: false,
            not_on_library_result: BTreeSet::new(),
            exempt,
        },
        CallContext::default(),
    )
}

/// What `find` reports on the passing fixture of `rule` with its facts.
fn passing<F>(rule: &str, find: F) -> Vec<Span>
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "passing.java").expect("passing fixture");
    let facts = crate::fixtures::facts_of(rule, &source);
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    find(&JavaFrontend.parse(&unit).tree, &facts)
}

#[test]
fn primitive_array_is_reported_only_as_the_sole_vararg_of_a_spread_method() {
    let rule = "va-primitive-array-passed-to-object-vararg";
    assert_typed(rule, vararg_primitive_array());
    assert!(passing(rule, vararg_primitive_array()).is_empty());
}

#[test]
fn ignored_result_call_match_skips_void_methods() {
    let rule = "return-value-ignored";
    let find = || {
        ignored_calls(["java.lang.String".to_owned()].into(), BTreeSet::new(), Exempt::DeliberateDiscard)
    };
    assert!(passing(rule, find()).is_empty());
    assert_typed(rule, find());
}

fn always_null_lines(body: &str) -> Vec<usize> {
    let text = format!("class A {{\n{body}\n}}\n");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    NullDataflowCheck::new(Pattern::AlwaysNull, "null".to_owned())
        .matches_typed(&tree, &unit, &UnitTypeFacts::default())
        .iter()
        .filter_map(|hit| hit.span.map(|span| span.start_line()))
        .collect()
}

#[test]
fn an_assignment_in_a_guarded_operand_makes_the_variable_unknown() {
    let body = "boolean t(boolean f) {\nString s = null;\nboolean b = f && (s = \"x\").isEmpty();\nreturn s.isEmpty();\n}";
    assert!(always_null_lines(body).is_empty());
    assert_eq!(
        always_null_lines(&body.replace("s = \"x\"", "x = \"x\"")),
        vec![5]
    );
    assert!(always_null_lines(&body.replace("&&", "||")).is_empty());
}

fn int_comparison() -> BinaryRule {
    let range = Range {
        min: Some(i128::from(i32::MIN)),
        max: Some(i128::from(i32::MAX)),
    };
    BinaryRule {
        operators: ["==", "!=", "<", ">", "<=", ">="].map(str::to_owned).into(),
        types: BTreeMap::from([("int".to_owned(), range)]),
        both: false,
        either_operand: false,
        skips: Skips { non_negative_constants: false, narrowing_cast: false },
    }
}

#[test]
fn int_literals_with_a_radix_wrap_like_the_language_reads_them() {
    let rule = "int-bad-comparison-with-int-value";
    assert_typed(rule, binary_operand_type(int_comparison()));
    assert!(passing(rule, binary_operand_type(int_comparison())).is_empty());
}

#[test]
fn signed_byte_or_skips_two_non_negative_constants() {
    let rule = "bit-ior-of-signed-byte";
    let bytes = || BinaryRule {
        operators: ["|".to_owned()].into(),
        types: BTreeMap::from([("byte".to_owned(), Range::default())]),
        both: false,
        either_operand: true,
        skips: Skips { non_negative_constants: true, narrowing_cast: true },
    };
    assert_typed(rule, binary_operand_type(bytes()));
    assert!(passing(rule, binary_operand_type(bytes())).is_empty());
    let mut keeping = bytes();
    keeping.skips.non_negative_constants = false;
    assert!(!passing(rule, binary_operand_type(keeping)).is_empty());
    let mut widening = bytes();
    widening.skips.narrowing_cast = false;
    assert!(!passing(rule, binary_operand_type(widening)).is_empty());
}

fn format_calls() -> impl Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span> {
    let find = format_string(
        ["java.lang.String", "java.io.PrintStream"].map(str::to_owned).into(),
        ["format", "formatted", "printf"].map(str::to_owned).into(),
    );
    move |root, facts| find(root, facts).into_iter().map(|hit| hit.span).collect()
}

#[test]
fn format_comes_from_the_first_argument_or_after_a_locale_and_reads_named_constants() {
    let rule = "format-string";
    assert_typed(rule, format_calls());
    assert!(passing(rule, format_calls()).is_empty());
}

fn constants(body: &str) -> BTreeMap<String, String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, format!("class C {{\n{body}}}\n"))
        .expect("unit");
    format_constants::of(&JavaFrontend.parse(&unit).tree)
}

#[test]
fn a_final_field_of_literals_is_read_as_its_source_text() {
    let read = constants("static final String A = \"%s\" + \" %d\";\nfinal String B = \"x\";\n");
    assert_eq!(read.get("A").map(String::as_str), Some("%s %d"));
    assert_eq!(read.get("B").map(String::as_str), Some("x"));
}

#[test]
fn a_field_that_is_not_final_or_literal_or_is_declared_again_is_not_read() {
    assert!(constants("static String A = \"%s\";\nstatic final String B = p() + \"%s\";\n").is_empty());
    assert!(constants("static final String A = \"%s\";\nvoid m(String A) {}\n").is_empty());
    assert_eq!(format_constants::value("\"a + b\"").as_deref(), Some("a + b"));
    assert_eq!(format_constants::value("\"a\" + 1"), None);
}

#[test]
fn an_ignored_try_lock_is_reported_like_an_ignored_file_call() {
    let rule = "rv-return-value-ignored-bad-practice";
    let find = || {
        let locks = [
            "java.io.File",
            "java.util.concurrent.locks.Lock",
            "java.util.concurrent.locks.ReentrantLock",
            "java.util.concurrent.locks.ReentrantReadWriteLock.ReadLock",
            "java.util.concurrent.locks.ReentrantReadWriteLock.WriteLock",
        ];
        ignored_calls(
            locks.map(str::to_owned).into(),
            ["delete", "mkdir", "mkdirs", "renameTo", "createNewFile", "setReadOnly", "tryLock"]
                .map(str::to_owned)
                .into(),
            Exempt::Nothing,
        )
    };
    assert_typed(rule, find());
    assert!(passing(rule, find()).is_empty());
}

/// The switch fixtures ship `types.json`; the Java typer has to find the same switches (#1373).
#[test]
fn a_switch_default_the_compiler_needs_is_kept_with_native_facts() {
    let rule = "exhaustive-switch-has-default";
    let lines = |file: &str| -> Vec<String> {
        let source = fixture(rule, file).expect("fixture");
        let facts = crate::fixtures::native_facts_of(&source);
        let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
        enum_switch::removable_default()(&JavaFrontend.parse(&unit).tree, &facts)
            .iter()
            .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
            .collect()
    };
    assert_eq!(lines("violating.java"), fixtures::expected(rule));
    assert!(lines("passing.java").is_empty());
}
