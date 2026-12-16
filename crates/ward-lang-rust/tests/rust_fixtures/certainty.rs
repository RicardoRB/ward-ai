//! Rules that mirror a lint which needs a type or the crate's exports report `low` where the syntax cannot tell
//! (#1237): the shapes below are not reported with high certainty, and the shapes that are sure still are.
use super::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_rust::application::checks::rust_providers;

/// The certainty of each finding that `rule` reports on `source`.
fn certainties(rule: &str, source: &str) -> Vec<Certainty> {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units = vec![SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit")];
    let frontends: Vec<_> = engine.1.iter().map(|support| support.for_units(&units, &Default::default(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect();
    let definition: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:rust/{rule}")).collect();
    assert_eq!(definition.len(), 1, "{rule} is a bundled rule");
    let result = engine.0.run(&units, &frontends, &definition);
    result.findings().iter().map(|finding| finding.certainty()).collect()
}

const LOW: [Certainty; 1] = [Certainty::Low];
const HIGH: [Certainty; 1] = [Certainty::High];

#[test]
fn a_find_that_is_not_an_iterator_search_is_low_and_one_with_a_closure_is_high() {
    assert_eq!(certainties("search-is-some", "fn f(r: &Registry) -> bool { r.find(\"a\").is_some() }"), LOW);
    assert_eq!(certainties("search-is-some", "fn f(v: &[u8]) -> bool { v.iter().find(|x| **x > 1).is_some() }"), HIGH);
}

#[test]
fn an_err_expect_whose_ok_type_may_lack_debug_is_low() {
    assert_eq!(certainties("err-expect", "fn f(r: Result<Opaque, String>) { r.err().expect(\"e\"); }"), LOW);
}

#[test]
fn cloning_an_iterator_into_a_vec_is_low_without_the_type_of_the_receiver() {
    assert_eq!(certainties("iter-cloned-collect", "fn f(s: &Set) -> Vec<u8> { s.iter().cloned().collect::<Vec<_>>() }"), LOW);
}

#[test]
fn a_public_len_is_low_because_a_file_does_not_show_what_the_crate_exports() {
    let source = "pub struct Cache(Vec<u8>);\nimpl Cache { pub fn len(&self) -> usize { self.0.len() } }";
    assert_eq!(certainties("len-without-is-empty", source), LOW);
}

#[test]
fn a_lifetime_that_an_input_type_may_hide_is_low_and_one_on_plain_types_is_high() {
    let hidden = "pub fn names<'a>(doc: &'a Doc) -> Vec<&'a Element> { doc.all() }";
    assert_eq!(certainties("needless-lifetimes", hidden), LOW);
    let plain = "pub fn first<'a>(items: &'a [u32], at: usize) -> &'a u32 { &items[at] }";
    assert_eq!(certainties("needless-lifetimes", plain), HIGH);
    let declared = "struct Pair { a: u8 }\npub fn pick<'a>(pair: &'a Pair) -> &'a u8 { &pair.a }";
    assert_eq!(certainties("needless-lifetimes", declared), HIGH);
    let carrying = "struct Doc<'x> { a: &'x u8 }\npub fn pick<'a>(doc: &'a Doc) -> &'a u8 { doc.a }";
    assert_eq!(certainties("needless-lifetimes", carrying), LOW);
}

#[test]
fn a_from_method_with_a_typed_self_is_not_the_receiver_the_name_rules_out() {
    let typed = "impl A { fn from_clause(self: &Arc<Self>) -> u8 { 1 } }";
    assert_eq!(certainties("wrong-self-convention", typed), LOW);
    let plain = "impl A { fn from_clause(&self) -> u8 { 1 } }";
    assert_eq!(certainties("wrong-self-convention", plain), HIGH);
}

#[test]
fn an_arm_that_cannot_move_past_an_overlapping_arm_is_low() {
    let crossing = "fn f(t: T) -> u8 { match t { T::Var(_) => 0, T::Wild { bound: Some(b), up: true } => 1, T::Wild { .. } => 0 } }";
    assert_eq!(certainties("match-same-arms", crossing), LOW);
    let apart = "fn f(t: T) -> u8 { match t { T::A => 0, T::B => 1, T::C => 0 } }";
    assert_eq!(certainties("match-same-arms", apart), HIGH);
}

#[test]
fn an_assert_of_a_comparison_is_high_only_when_a_literal_gives_the_type() {
    assert_eq!(certainties("manual-assert-eq", "fn f(a: Opaque, b: Opaque) { assert!(a == b); }"), LOW);
    assert_eq!(certainties("manual-assert-eq", "fn f(a: u8) { assert!(a != 3, \"m\"); }"), HIGH);
    assert_eq!(certainties("manual-assert-eq", "fn f(a: &str) { assert!(\"x\" == a); }"), HIGH);
}
