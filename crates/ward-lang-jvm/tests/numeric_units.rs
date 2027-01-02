//! Direct cases of the numeric checks, run with the type facts of their fixtures and inline.

#[path = "common/fixtures.rs"]
mod fixtures;

use ward_lang_jvm::domain::checks::declarations::declaration_rules::incorrect_main_method;
use fixtures::assert_typed;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::numbers::numeric_checks as numeric;
use ward_lang_jvm::domain::checks::finder_checks::{FindBoxed, TypedFind, TypedHitFind};
use ward_lang_jvm::domain::checks::numbers::value_range::value_range_condition;

fn hit_spans(find: TypedHitFind) -> TypedFind {
    Box::new(move |root, types| find(root, types).into_iter().map(|h| h.span).collect())
}

fn plain(find: &FindBoxed, source: &str) -> Vec<(usize, usize)> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .iter()
        .map(|hit| (hit.span.start_line(), hit.span.start_column()))
        .collect()
}

fn sizes(comparisons: &[&str], array_length: bool) -> numeric::Sizes {
    numeric::Sizes {
        types: ["java.util.Collection", "java.util.Map", "java.lang.CharSequence"]
            .map(str::to_owned)
            .into(),
        comparisons: comparisons.iter().map(|c| (*c).to_owned()).collect::<BTreeSet<_>>(),
        array_length,
    }
}

#[test]
fn typed_numeric_checks_report_their_fixtures() {
    assert_typed("fl-math-using-float-precision", numeric::float_precision());
    assert_typed("lossy-primitive-compare", hit_spans(numeric::lossy_primitive_compare()));
    assert_typed("uc-useless-condition-type", hit_spans(numeric::type_range_condition()));
    assert_typed(
        "size-greater-than-or-equals-zero",
        hit_spans(numeric::nonnegative_size_comparison(sizes(&["size>=0"], true))),
    );
    assert_typed(
        "int-bad-comparison-with-nonnegative-value",
        hit_spans(numeric::nonnegative_size_comparison(sizes(
            &["size>=0", "size<0", "0>size", "0<=size"],
            false,
        ))),
    );
}

#[test]
fn constants_that_overflow_are_reported() {
    let find = numeric::constant_overflow();
    let bad = "class A { int a = Integer.MAX_VALUE + 1; long b = 4_000_000_000L * 4_000_000_000L; int c = -(Integer.MIN_VALUE) ; }";
    assert_eq!(plain(&find, bad).len(), 3);
    let good = "class A { int a = 2147483647; long b = Integer.MAX_VALUE + 1L; int c = 3 * 4 - 2; int d = 010 + 1; }";
    assert!(plain(&find, good).is_empty());
    assert_eq!(plain(&find, "class A { int a = (1 + 2147483647); }").len(), 1);
    assert_eq!(plain(&find, "class A { int a = 2147483647 + 1 - 5; }").len(), 1);
}

#[test]
fn a_condition_the_guards_already_decide_is_reported() {
    let find = value_range_condition();
    let bad = "class A { void m(int x) { if (x > 10) { if (x > 5) { go(); } } } }";
    assert_eq!(plain(&find, bad), [(1, 45)]);
    let else_branch = "class A { void m(int x) { if (x > 10) { go(); } else { if (x > 10) { go(); } } } }";
    assert_eq!(plain(&find, else_branch).len(), 1);
    let logical = "class A { void m(int x) { if (x > 10 && x > 5) { go(); } } }";
    assert_eq!(plain(&find, logical).len(), 1);
    let flipped = "class A { void m(int x) { if (10 < x) { if (5 < x) { go(); } } } }";
    assert_eq!(plain(&find, flipped).len(), 1);
    let reassigned = "class A { void m(int x) { if (x > 10) { x = 0; if (x > 5) { go(); } } } }";
    assert!(plain(&find, reassigned).is_empty());
    let free = "class A { void m(int x) { if (x > 10) { if (x > 20) { go(); } } } }";
    assert!(plain(&find, free).is_empty());
    let untracked = "class A { void m(double x) { if (x > 10) { if (x > 5) { go(); } } } }";
    assert!(plain(&find, untracked).is_empty());
}

#[test]
fn a_main_that_is_only_not_public_static_is_reported_before_release_21() {
    let source = "class A {\n  static void main(String[] args) {}\n}\nclass B {\n  public static int main(String[] args) { return 0; }\n}\n";
    let lines = |release| {
        plain(&incorrect_main_method(release), source).iter().map(|(line, _)| *line).collect::<Vec<_>>()
    };
    assert_eq!(lines(0), [5], "the release is unknown");
    assert_eq!(lines(17), [2, 5]);
    assert_eq!(lines(21), [5]);
}
