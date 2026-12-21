//! `rust-sql-string-formatting` on parsed Rust code: which `format!` texts handed to a query method are reported.
mod lint_support;

use lint_support::{reported, sure, unsure};

const CHECK: &str = "rust-sql-string-formatting";
const QUERY_METHODS: [&str; 13] = [
    "execute",
    "execute_batch",
    "batch_execute",
    "prepare",
    "prepare_cached",
    "query",
    "query_row",
    "query_one",
    "query_opt",
    "query_map",
    "query_as",
    "query_scalar",
    "sql_query",
];
const QUERY_FUNCTIONS: [&str; 4] = ["query", "query_as", "query_scalar", "sql_query"];

fn statement(body: &str) -> String {
    format!("fn run() {{\n    {body};\n}}\n")
}

/// Whether the check reports the statement `body`, and then only as a guess.
fn flagged(body: &str) -> bool {
    let source = statement(body);
    let found = unsure(CHECK, &source);
    assert!(sure(CHECK, &source).is_empty(), "{body}: a finding is never sure");
    !found.is_empty()
}

#[test]
fn every_query_method_with_a_formatted_text_is_reported_where_the_call_starts() {
    for method in QUERY_METHODS {
        let source = statement(&format!("db.{method}(format!(\"select {{}}\", id))"));
        assert_eq!(reported(CHECK, &source), ["2:5"], "{method}");
    }
}

#[test]
fn every_query_function_with_a_formatted_text_is_reported() {
    for function in QUERY_FUNCTIONS {
        assert!(flagged(&format!("{function}(format!(\"select {{}}\", id))")), "{function}");
        assert!(flagged(&format!("sqlx::{function}(format!(\"select {{}}\", id))")), "sqlx::{function}");
    }
}

#[test]
fn a_function_or_method_that_is_not_a_query_is_not_reported() {
    assert!(!flagged("fetch(format!(\"select {}\", id))"));
    assert!(!flagged("db.fetch(format!(\"select {}\", id))"));
    assert!(!flagged("db.queryx(format!(\"select {}\", id))"));
    assert!(!flagged("sqlx::fetch(format!(\"select {}\", id))"));
    assert!(!flagged("db.query_as_of(format!(\"select {}\", id))"));
}

#[test]
fn a_query_method_name_is_not_a_query_function() {
    assert!(!flagged("execute(format!(\"select {}\", id))"));
    assert!(!flagged("prepare_cached(format!(\"select {}\", id))"));
}

#[test]
fn a_borrowed_formatted_text_is_reported_like_an_owned_one() {
    assert!(flagged("db.execute(&format!(\"select {}\", id), [])"));
    assert!(flagged("query(&format!(\"select {}\", id))"));
}

#[test]
fn only_the_first_argument_is_read() {
    assert!(!flagged("db.execute(\"select 1\", format!(\"{}\", id))"));
    assert!(!flagged("db.execute(sql, &format!(\"{}\", id))"));
}

#[test]
fn a_first_argument_that_is_not_a_format_macro_is_not_reported() {
    assert!(!flagged("db.execute(vec![id])"));
    assert!(!flagged("db.execute(my::format!(\"{}\", id))"));
    assert!(!flagged("db.execute(\"select 1\")"));
    assert!(!flagged("db.execute(sql)"));
    assert!(!flagged("db.execute()"));
    assert!(!flagged("db.execute(&sql)"));
}

#[test]
fn a_value_that_is_not_fixed_at_compile_time_is_reported() {
    for argument in ["id", "user.id", "Limit", "limit", "_", "_1_", "LIMIT()", "::LIMIT", "a::Limit", "a::B::c", "Self::x", "id()", "-id", "&id", "'", "1 + id"] {
        assert!(flagged(&format!("db.execute(format!(\"select {{}}\", {argument}), [])")), "{argument}");
    }
}

#[test]
fn a_literal_or_a_constant_is_fixed_at_compile_time() {
    for argument in ["1", "-1", "1.5", "1_000", "0xFF", "10u8", "\"a\"", "'a'", "true", "false", "&1", "&\"a\"", "LIMIT", "&LIMIT", "A", "MAX_ROWS", "ROW2", "crate::LIMIT", "a::b::MAX_ROWS", "Self::LIMIT"] {
        assert!(!flagged(&format!("db.execute(format!(\"select {{}}\", {argument}), [])")), "{argument}");
    }
}

#[test]
fn every_argument_must_be_fixed() {
    assert!(!flagged("db.execute(format!(\"{} {}\", 1, LIMIT))"));
    assert!(flagged("db.execute(format!(\"{} {}\", 1, id))"));
    assert!(flagged("db.execute(format!(\"{} {}\", id, 1))"));
}

#[test]
fn a_text_without_placeholders_is_fixed() {
    assert!(!flagged("db.execute(format!(\"select 1\"))"));
    assert!(!flagged("db.execute(format!(r\"select 1\"))"));
    assert!(!flagged("db.execute(format!(r#\"select \"a\"\"#))"));
}

#[test]
fn a_template_that_is_not_a_literal_is_reported() {
    assert!(flagged("db.execute(format!(TEMPLATE, 1))"));
    assert!(flagged("db.execute(format!(concat!(\"a\", \"{}\"), 1))"));
}

#[test]
fn a_named_argument_is_fixed_when_its_value_is() {
    assert!(!flagged("db.execute(format!(\"select {n}\", n = 1))"));
    assert!(!flagged("db.execute(format!(\"select {n}\", n = LIMIT))"));
    assert!(flagged("db.execute(format!(\"select {n}\", n = id))"));
    assert!(flagged("db.execute(format!(\"select {n} {m}\", n = 1, m = id))"));
    assert!(flagged("db.execute(format!(\"select {n} {m}\", n = id, m = 1))"));
}

#[test]
fn a_name_a_placeholder_captures_is_fixed_only_when_it_is_in_upper_case_or_named() {
    assert!(flagged("db.execute(format!(\"select {id}\"))"));
    assert!(flagged("db.execute(format!(\"select {id:?}\"))"));
    assert!(flagged("db.execute(format!(\"select { id }\"))"));
    assert!(flagged("db.execute(format!(\"select {Limit}\"))"));
    assert!(!flagged("db.execute(format!(\"select {LIMIT}\"))"));
    assert!(!flagged("db.execute(format!(\"select {LIMIT:>4}\"))"));
    assert!(!flagged("db.execute(format!(\"select {LIMIT} {MAX_ROWS}\"))"));
    assert!(flagged("db.execute(format!(\"select {LIMIT} {id}\"))"));
    assert!(flagged("db.execute(format!(\"select {id} {LIMIT}\"))"));
}

#[test]
fn a_captured_name_that_a_named_argument_gives_is_fixed() {
    assert!(!flagged("db.execute(format!(\"select {n}\", n = 1))"));
    assert!(flagged("db.execute(format!(\"select {n} {m}\", n = 1))"));
}

#[test]
fn a_width_or_precision_taken_from_a_name_is_captured() {
    assert!(flagged("db.execute(format!(\"{:w$}\", 1))"));
    assert!(flagged("db.execute(format!(\"{:.p$}\", 1))"));
    assert!(flagged("db.execute(format!(\"{:>w$.p$}\", 1))"));
    assert!(flagged("db.execute(format!(\"{:>WIDTH$.p$}\", 1))"));
    assert!(flagged("db.execute(format!(\"{:>w$.PREC$}\", 1))"));
    assert!(!flagged("db.execute(format!(\"{:>WIDTH$.PREC$}\", 1))"));
    assert!(!flagged("db.execute(format!(\"{:WIDTH$}\", 1))"));
    assert!(!flagged("db.execute(format!(\"{:w$}\", 1, w = 3))"));
    assert!(!flagged("db.execute(format!(\"{:>1$}\", 1, 3))"));
    assert!(!flagged("db.execute(format!(\"{0:>1$}\", 1, 3))"));
    assert!(!flagged("db.execute(format!(\"{:>4}\", 1))"));
}

#[test]
fn positional_placeholders_capture_no_name() {
    assert!(!flagged("db.execute(format!(\"{} {0} {1:?}\", 1, 2))"));
    assert!(!flagged("db.execute(format!(\"{:?}\", 1))"));
}

#[test]
fn a_doubled_brace_is_not_a_placeholder() {
    assert!(!flagged("db.execute(format!(\"{{id}}\"))"));
    assert!(!flagged("db.execute(format!(\"a {{id}} b\"))"));
    assert!(!flagged("db.execute(format!(\"x{{id}}\"))"));
    assert!(flagged("db.execute(format!(\"{{{id}}}\"))"));
    assert!(flagged("db.execute(format!(\"{{ {id} }}\"))"));
}

#[test]
fn a_backslash_escape_in_a_text_is_skipped_before_its_braces_are_read() {
    assert!(flagged("db.execute(format!(\"\\n{id}\"))"));
    assert!(flagged("db.execute(format!(\"a\\tb {id}\"))"));
    assert!(flagged("db.execute(format!(\"\\\\{id}\"))"));
    assert!(flagged("db.execute(format!(\"\\u{41}{id}\"))"));
    assert!(flagged("db.execute(format!(\"\\u{1F600} {id}\"))"));
    assert!(!flagged("db.execute(format!(\"\\u{1F600} {LIMIT}\"))"));
    assert!(!flagged("db.execute(format!(\"\\n\\u{41}\\r{LIMIT}\"))"));
}

#[test]
fn a_raw_text_has_no_escapes() {
    assert!(flagged("db.execute(format!(r\"\\{id}\"))"));
    assert!(flagged("db.execute(format!(r\"\\n{id}\"))"));
    assert!(flagged("db.execute(format!(r#\"select {id}\"#))"));
    assert!(flagged("db.execute(format!(r##\"select \"# {id}\"##))"));
    assert!(!flagged("db.execute(format!(r#\"select {LIMIT}\"#))"));
    assert!(!flagged("db.execute(format!(r##\"select \"# {LIMIT}\"##, ))"));
    assert!(!flagged("db.execute(format!(r#\"select {n}\"#, n = 1))"));
}

#[test]
fn every_statement_that_formats_a_text_is_reported_on_its_own() {
    let source = "fn run() {\n    db.execute(format!(\"a {}\", id));\n    db.execute(format!(\"a {}\", 1));\n    db.execute(format!(\"b {}\", name));\n}\n";
    assert_eq!(reported(CHECK, source), ["2:5", "4:5"]);
}

#[test]
fn a_call_inside_another_call_is_reported_too() {
    let source = "fn run() {\n    outer(db.execute(format!(\"a {}\", id)));\n}\n";
    assert_eq!(reported(CHECK, source), ["2:11"]);
}
