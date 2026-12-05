//! Typed checks whose fixtures gained passing cases: each must still report its violating fixture
//! and now spare the new passing cases, with the type facts of the fixture (#1079).

#[path = "common/fixtures.rs"]
mod fixtures;

use fixtures::{assert_typed, fixture};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_jvm::domain::checks::operands::{BinaryRule, Range, binary_operand_type};
use ward_lang_jvm::domain::checks::null_flow::{NullDataflowCheck, Pattern};
use ward_lang_jvm::domain::checks::call_match::{CallContext, Criteria, finder};
use ward_lang_jvm::domain::checks::result_checks::vararg_primitive_array;

/// What `find` reports on the passing fixture of `rule` with its facts.
fn passing<F>(rule: &str, find: F) -> Vec<Span>
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "passing.java").expect("passing fixture");
    let json = fixture(rule, "types.json").unwrap_or_else(|| "{}".to_owned());
    let facts = parse_type_facts(&json).expect("facts");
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
        finder(
            Criteria {
                declaring_types: ["java.lang.String".to_owned()].into(),
                names: BTreeSet::new(),
                receiver_types: BTreeSet::new(),
                receiver_array: false,
                text: JavaRegex::new("").expect("pattern"),
                spaced_text: JavaRegex::new("").expect("pattern"),
                ignored: true,
                argument_types: BTreeSet::new(),
                any_argument_types: BTreeSet::new(),
                argument_primitive_array: false,
            },
            CallContext::default(),
        )
    };
    assert!(passing(rule, find()).is_empty());
    assert_typed(rule, find());
}

fn always_null_lines(body: &str) -> Vec<usize> {
    let text = format!("class A {{\n{body}\n}}\n");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &text).expect("unit");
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
        skip_non_negative_constants: false,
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
        skip_non_negative_constants: true,
    };
    assert_typed(rule, binary_operand_type(bytes()));
    assert!(passing(rule, binary_operand_type(bytes())).is_empty());
    let mut keeping = bytes();
    keeping.skip_non_negative_constants = false;
    assert!(!passing(rule, binary_operand_type(keeping)).is_empty());
}
