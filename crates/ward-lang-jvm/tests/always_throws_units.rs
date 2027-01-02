//! Direct cases of the always-throws check and of the `java.time` text validators.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::dates::always_throws::{always_throws, need};
use ward_lang_jvm::domain::checks::finder_checks::TypedHitCheck;
use ward_lang_jvm::domain::checks::dates::time_parse::accepts;

/// A fact about `len` characters at `at` of the statement, as JSON.
type Fact = (usize, usize, String);

/// A call fact: the written call, the declaring type, the method and whether it is static.
fn call(written: &str, owner: &str, name: &str, is_static: bool) -> Fact {
    let json = format!(
        r#"{{"call": {{"declaring": {{"name": "{owner}"}}, "name": "{name}", "params": [],
            "returns": {{"name": "java.lang.Object"}}, "static": {is_static}, "varargs": false}}}}"#
    );
    (0, written.len(), json)
}

fn constant(at: usize, len: usize, json: &str) -> Fact {
    (at, len, format!(r#"{{"constant": {json}}}"#))
}

/// The messages for the statement `stmt;` given facts by the written text they describe; the
/// first fact with the whole statement is the call.
fn reports(stmt: &str, facts: &[Fact]) -> Vec<String> {
    let text = format!("class A {{\n  void f() {{\n    {stmt};\n  }}\n}}\n");
    let entries: Vec<String> = facts
        .iter()
        .map(|(at, len, json)| format!("\"3:{}-3:{}\": {json}", 5 + at, 4 + at + len))
        .collect();
    let types = parse_type_facts(&format!("{{{}}}", entries.join(","))).expect("facts");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    TypedHitCheck::new("{value}".to_owned(), need(), always_throws())
        .matches_typed(&tree, &unit, &types)
        .into_iter()
        .map(|hit| hit.message)
        .collect()
}

/// Where the argument starts in `UUID.fromString(` and `ByteString.fromHex(`.
const UUID_ARG: usize = 16;
const HEX_ARG: usize = 19;

fn uuid(text: &str) -> Vec<String> {
    let stmt = format!("UUID.fromString(\"{text}\")");
    reports(
        &stmt,
        &[
            call(&stmt, "java.util.UUID", "fromString", true),
            constant(UUID_ARG, text.len() + 2, &format!("\"{text}\"")),
        ],
    )
}

#[test]
fn a_uuid_text_fails_by_structure_or_by_a_piece() {
    let class = |name: &str| vec![format!("This call will fail at runtime with a {name}")];
    assert_eq!(uuid("zzz"), class("IllegalArgumentException"));
    assert_eq!(uuid("1-2-3-4-5-6"), class("IllegalArgumentException"));
    assert_eq!(uuid("123e4567-e89b-12d3-a456-4266141740000000"), class("IllegalArgumentException"));
    assert_eq!(uuid("g-1-1-1-1"), class("NumberFormatException"));
    assert_eq!(uuid("-1-1-1-1"), class("NumberFormatException"));
    assert_eq!(uuid("ffffffffffffffff-1-1-1-1"), class("NumberFormatException"));
    assert!(uuid("123e4567-e89b-12d3-a456-426614174000").is_empty());
    assert!(uuid("1-1-1-1-1").is_empty());
    assert!(uuid("00000000000000001-1-1-1-1").is_empty());
    assert!(uuid("+1-1-1-1-7fffffffffffffff").is_empty());
}

#[test]
fn hex_text_must_be_even_and_hexadecimal() {
    let run = |text: &str| {
        let stmt = format!("ByteString.fromHex(\"{text}\")");
        reports(
            &stmt,
            &[
                call(&stmt, "com.google.protobuf.ByteString", "fromHex", true),
                constant(HEX_ARG, text.len() + 2, &format!("\"{text}\"")),
            ],
        )
    };
    assert_eq!(run("abc").len(), 1);
    assert_eq!(run("zz").len(), 1);
    assert!(run("abCD09").is_empty());
}

#[test]
fn an_instant_moved_by_months_or_years_fails() {
    let run = |method: &str, period: &str, is_static: bool| {
        let stmt = format!("now.{method}(Period.{period}(1))");
        let inner = format!("Period.{period}(1)");
        let (_, len, json) = call(&inner, "java.time.Period", period, is_static);
        let at = "now.".len() + method.len() + 1;
        reports(
            &stmt,
            &[
                call(&stmt, "java.time.Instant", method, false),
                (at, len, json),
            ],
        )
    };
    assert_eq!(run("plus", "ofMonths", true).len(), 1);
    assert_eq!(run("minus", "ofYears", true).len(), 1);
    assert!(run("plus", "ofDays", true).is_empty());
    assert!(run("plus", "ofMonths", false).is_empty());
    assert!(run("with", "ofMonths", true).is_empty());
}

#[test]
fn a_repeated_constant_key_of_an_immutable_map_fails() {
    let run = |owner: &str, args: &[&str]| {
        let stmt = format!("Map.of({})", args.join(", "));
        let mut facts = vec![call(&stmt, owner, "of", true)];
        let mut at = "Map.of(".len();
        for arg in args {
            facts.push(constant(at, arg.len(), arg));
            at += arg.len() + 2;
        }
        reports(&stmt, &facts)
    };
    let map = "com.google.common.collect.ImmutableMap";
    let bimap = "com.google.common.collect.ImmutableBiMap";
    assert_eq!(run(map, &["\"a\"", "1", "\"a\"", "2"]).len(), 1);
    assert!(run(map, &["\"a\"", "1", "\"b\"", "1"]).is_empty());
    assert_eq!(run(bimap, &["\"a\"", "1", "\"b\"", "1"]).len(), 1);
    assert!(run("com.example.Other", &["\"a\"", "1", "\"a\"", "2"]).is_empty());
}

#[test]
fn java_time_texts_are_validated_by_type() {
    for (kind, good, bad) in [
        ("Instant", "2020-01-01T00:00:00Z", "not an instant"),
        ("Instant", "2020-01-01T00:00:00.123456789+01:00", "2020-01-01T00:00Z"),
        ("LocalDate", "2020-02-29", "2021-02-29"),
        ("LocalDate", "-0001-12-31", "2020-13-01"),
        ("LocalDate", "+12345-01-01", "2020-1-01"),
        ("LocalTime", "10:15", "24:00"),
        ("LocalTime", "10:15:30.5", "10:15.5"),
        ("LocalDateTime", "2020-01-01T10:15:30", "2020-01-01 10:15"),
        ("OffsetDateTime", "2020-01-01T10:15:30+01:00", "2020-01-01T10:15:30"),
        ("ZonedDateTime", "2020-01-01T10:15:30Z[Europe/Paris]", "2020-01-01"),
        ("OffsetTime", "10:15:30Z", "10:15:30"),
        ("Year", "2020", "20"),
        ("YearMonth", "2020-02", "2020-13"),
        ("MonthDay", "--02-29", "--04-31"),
        ("Duration", "PT1H30M", "PT"),
        ("Duration", "-P1DT2.5S", "P"),
        ("Period", "P1Y2M3W4D", "P"),
        ("Period", "-P1M", "1Y"),
    ] {
        let full = format!("java.time.{kind}");
        assert!(accepts(&full, good), "{kind} {good}");
        assert!(!accepts(&full, bad), "{kind} {bad}");
    }
    assert!(accepts("java.time.Clock", "anything"));
    assert!(accepts("java.time.Instant", "2020-01-01T24:00:00Z"));
    assert!(accepts("java.time.Instant", "2020-01-01T23:59:60Z"));
}
