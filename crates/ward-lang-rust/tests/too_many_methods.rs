//! `rust-too-many-methods` on parsed Rust code: which accessors an inherent `impl` block leaves out of its count.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;

/// The `{value}/{max}` of each block of `source` that has more than `max` functions that are not accessors.
fn reported(source: &str, max: usize) -> Vec<String> {
    let body = RuleBody::parse(&format!("check = \"rust-too-many-methods\"\nmax = {max}\nmessage = \"{{value}}/{{max}}\"\n")).expect("body");
    let factory = RustCheckProvider.checks().remove("rust-too-many-methods").expect("the check is registered");
    let BuiltCheck::Unit(check) = factory.create(&body).expect("check") else { panic!("a unit check") };
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    check.matches(&tree, &unit).into_iter().map(|found| found.message).collect()
}

fn block(functions: &[&str]) -> String {
    format!("struct S {{ a: u32 }}\nimpl S {{\n{}\n}}\n", functions.join("\n"))
}

#[test]
fn a_setter_of_a_parameter_and_a_builder_setter_are_not_counted() {
    let source = block(&["fn set_a(&mut self, v: u32) { self.a = v; }", "fn with_a(mut self, w: u32) -> Self { self.a = w; self }"]);
    assert!(reported(&source, 0).is_empty());
}

#[test]
fn a_setter_may_take_its_value_from_any_name_the_parameters_bind() {
    let source = block(&["fn set_a(&mut self, (first, second): (u32, u32)) { self.a = second; }"]);
    assert!(reported(&source, 0).is_empty());
}

#[test]
fn an_assignment_of_a_name_that_is_no_parameter_is_a_method() {
    for value in ["xyzzy", "other", "u32", "self"] {
        let source = block(&[&format!("fn set_a(&mut self, v: u32) {{ self.a = {value}; }}")]);
        assert_eq!(reported(&source, 0), ["1/0"], "{value}");
    }
}

#[test]
fn a_getter_is_not_counted_but_a_longer_body_is() {
    let source = block(&["fn a(&self) -> &u32 { &self.a }", "fn b(&self) -> u32 { self.0 }", "fn c(&self) -> u32 { self.a + 1 }", "fn d(&self) -> usize { self.a.len() }"]);
    assert_eq!(reported(&source, 0), ["2/0"]);
}

#[test]
fn a_block_is_reported_only_above_the_limit_and_each_block_is_counted_on_its_own() {
    let source = format!("{}{}", block(&["fn a(&self) -> u32 { 1 }", "fn b(&self) -> u32 { 2 }"]), block(&["fn c(&self) -> u32 { 3 }"]));
    assert_eq!(reported(&source, 1), ["2/1"]);
    assert!(reported(&source, 2).is_empty());
}
