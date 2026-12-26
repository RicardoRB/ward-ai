//! The boolean flag parameter check, run on small sources.
use ward_lang_rust::domain::flag_parameter::BooleanFlagParameterCheck;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;

fn reported(path: &str, source: &str, max_lines: usize) -> Vec<(usize, usize)> {
    let unit = SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    BooleanFlagParameterCheck::boxed(max_lines, "flag".to_owned())
        .matches(&tree, &unit)
        .iter()
        .filter_map(|found| found.span.map(|span| (span.start_line(), span.start_column())))
        .collect()
}

fn function(header: &str, test: &str) -> String {
    format!("{header} {{\n    let mut total = 0;\n    {test}\n    total += 1;\n    total += 2;\n    total\n}}\n")
}

#[test]
fn a_flag_that_only_decides_a_branch_of_a_long_body_is_reported() {
    let source = function("pub fn run(n: u32, fast: bool) -> u32", "if !fast && n > 1 { total += n; }");
    assert_eq!(reported("src/lib.rs", &source, 3), vec![(1, 20)]);
}

#[test]
fn a_flag_used_as_a_value_is_left_alone() {
    for test in ["let kept = fast;", "total += u32::from(fast);", "keep(fast);", "if fast == other { total += 1; }", "println!(\"{fast}\");"] {
        let source = function("pub fn run(n: u32, other: bool, fast: bool) -> u32", test);
        assert_eq!(reported("src/lib.rs", &source, 3), Vec::<(usize, usize)>::new(), "{test}");
    }
}

#[test]
fn a_short_private_or_test_function_is_left_alone() {
    let source = function("pub fn run(fast: bool) -> u32", "if fast { total += 1; }");
    assert!(reported("src/lib.rs", &source, 30).is_empty());
    let private = function("fn run(fast: bool) -> u32", "if fast { total += 1; }");
    assert!(reported("src/lib.rs", &private, 3).is_empty());
    let public = function("pub fn run(fast: bool) -> u32", "if fast { total += 1; }");
    assert!(reported("tests/run.rs", &public, 3).is_empty());
    let module = format!("#[cfg(test)]\nmod tests {{\n{public}}}\n");
    assert!(reported("src/lib.rs", &module, 3).is_empty());
}
