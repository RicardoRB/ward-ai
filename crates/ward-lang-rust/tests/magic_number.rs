//! `rust-magic-number` on parsed Rust code: which literals of a file the check reports.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;

fn reported(path: &str, source: &str) -> Vec<String> {
    let body = RuleBody::parse("check = \"rust-magic-number\"\nmessage = \"{value}\"\n").expect("body");
    let factory = RustCheckProvider.checks().remove("rust-magic-number").expect("the check is registered");
    let BuiltCheck::Unit(check) = factory.create(&body).expect("check") else { panic!("a unit check") };
    let unit = SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    check.matches(&tree, &unit).into_iter().map(|found| found.message).collect()
}

#[test]
fn a_number_in_a_string_or_a_comment_is_not_a_literal() {
    assert!(reported("src/lib.rs", "fn f() -> &'static str {\n    // 4096\n    \"4096\"\n}\n").is_empty());
}

#[test]
fn a_number_in_an_expression_is_reported_with_its_spelling() {
    assert_eq!(reported("src/lib.rs", "fn f(x: u32) -> u32 {\n    x + 4_096u32\n}\n"), ["4_096u32"]);
}

#[test]
fn a_let_names_its_literal_but_not_a_literal_inside_a_larger_initializer() {
    assert!(reported("src/lib.rs", "fn f() {\n    let size = -7;\n}\n").is_empty());
    assert_eq!(reported("src/lib.rs", "fn f(x: u32) {\n    let size = x + 7;\n}\n"), ["7"]);
}

#[test]
fn constants_discriminants_attributes_and_array_lengths_are_not_magic() {
    let source = "const A: u32 = 5 * 6;\nstatic B: u32 = 7;\nenum E { X = 9 }\n#[repr(align(64))]\nstruct S;\nfn f() -> [u8; 33] {\n    [0; 33]\n}\n";
    assert!(reported("src/lib.rs", source).is_empty());
}

#[test]
fn bit_patterns_and_the_operands_of_shifts_and_masks_are_not_magic() {
    let source = "fn f(x: u32) -> u32 {\n    let mut y = (x >> 24) & 255 | 0xF0;\n    y <<= 3;\n    y ^= 7;\n    y\n}\n";
    assert!(reported("src/lib.rs", source).is_empty());
    assert_eq!(reported("src/lib.rs", "fn f(x: u32) -> u32 {\n    x * 24 + (x >> 24)\n}\n"), ["24"]);
}

#[test]
fn a_bit_width_in_arithmetic_is_not_magic_but_as_a_limit_it_is() {
    let source = "fn f(x: u64, n: u32) -> u64 {\n    let a = 64 - n;\n    x % 64 + n as u64 * 8\n}\n";
    assert!(reported("src/lib.rs", source).is_empty());
    assert_eq!(reported("src/lib.rs", "fn f(n: u32) -> bool {\n    n <= 64\n}\n"), ["64"]);
    assert_eq!(reported("src/lib.rs", "fn f() -> Vec<u8> {\n    Vec::with_capacity(32)\n}\n"), ["32"]);
}

#[test]
fn the_position_in_an_index_is_not_magic_but_a_range_bound_is() {
    assert!(reported("src/lib.rs", "fn f(p: &[u8]) -> u8 {\n    p[7]\n}\n").is_empty());
    assert_eq!(reported("src/lib.rs", "fn f(p: &[u8]) -> &[u8] {\n    &p[7..]\n}\n"), ["7"]);
}

#[test]
fn the_length_argument_of_a_serializer_call_is_not_magic_but_another_method_is() {
    let source = "fn f<S>(s: S) {\n    s.serialize_struct(\"A\", 5);\n    s.serialize_seq(Some(3));\n    s.serialize_map(None);\n}\n";
    assert!(reported("src/lib.rs", source).is_empty());
    assert_eq!(reported("src/lib.rs", "fn f<S>(s: S) {\n    s.serialize_items(5);\n    s.push(Some(4));\n}\n"), ["5", "4"]);
}

#[test]
fn the_repeated_value_of_an_array_is_still_checked() {
    assert_eq!(reported("src/lib.rs", "fn f() -> [u8; 33] {\n    [7; 33]\n}\n"), ["7"]);
}

#[test]
fn test_functions_test_modules_and_test_directories_are_exempt() {
    let source = "#[test]\nfn a() {\n    f(5);\n}\n#[cfg(test)]\nmod tests {\n    fn b() {\n        f(6);\n    }\n}\n";
    assert!(reported("src/lib.rs", source).is_empty());
    assert!(reported("crates/x/tests/a.rs", "fn f() {\n    g(5);\n}\n").is_empty());
    assert!(reported("crates/x/src/tests.rs", "fn f() {\n    g(5);\n}\n").is_empty());
    assert!(reported("crates/x/examples/a.rs", "fn f() {\n    g(5);\n}\n").is_empty());
    assert_eq!(reported("src/lib.rs", "#[cfg(not(test))]\nfn c() {\n    f(5);\n}\n"), ["5"]);
    assert!(reported("src/lib.rs", "#[cfg(all(test, not(loom)))]\nfn d() {\n    f(5);\n}\n").is_empty());
}
