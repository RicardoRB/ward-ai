//! Helpers of the fact-lint tests that write one statement for each case: the cases of a check run together
//! as the statements of one function.
use crate::fact_support::{Spec, run, ty};
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef};
use ward_analysis_engine::domain::check::RuleCheck;

/// One statement of a function, the facts of its nodes and whether the check reports it.
pub struct Case {
    pub code: String,
    pub facts: Vec<Spec>,
    pub reported: bool,
}

pub fn case(code: &str, facts: Vec<Spec>, reported: bool) -> Case {
    Case { code: code.to_owned(), facts, reported }
}

pub fn prim(name: &str) -> TypeRef {
    TypeRef { primitive: true, ..ty(name) }
}

/// A call to a method declared by `declaring`, with the notes.
pub fn calls(declaring: Option<&str>, notes: &[&str]) -> SpanFacts {
    let target = CallTarget { declaring_type: declaring.map(ty), annotations: notes.iter().map(|note| (*note).to_owned()).collect(), ..CallTarget::default() };
    SpanFacts { call: Some(Box::new(target)), ..SpanFacts::default() }
}

const LINE_OF_FIRST_CASE: usize = 2;

/// Whether `check` reports each case, run together as the statements of one function.
pub fn reported(check: &dyn RuleCheck, cases: &[Case]) -> Vec<bool> {
    let body: String = cases.iter().map(|each| format!("    {}\n", each.code)).collect();
    let specs: Vec<Spec> = cases.iter().flat_map(|each| each.facts.clone()).collect();
    let lines = run(check, &format!("fn f() {{\n{body}}}\n"), &specs);
    (0..cases.len()).map(|row| lines.contains(&(row + LINE_OF_FIRST_CASE))).collect()
}

/// The check reports exactly the cases marked so.
pub fn assert_cases(check: &dyn RuleCheck, cases: &[Case]) {
    let wanted: Vec<bool> = cases.iter().map(|each| each.reported).collect();
    let found = reported(check, cases);
    let wrong: Vec<&str> = cases.iter().zip(wanted.iter().zip(&found)).filter(|(_, (want, got))| want != got).map(|(each, _)| each.code.as_str()).collect();
    assert!(wrong.is_empty(), "cases decided wrongly: {wrong:?}");
}
