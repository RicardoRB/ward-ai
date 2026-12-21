//! Helpers of the fact-lint tests that write the type facts of a small source by hand: a statement
//! for each case, and the facts of the nodes whose spelling is given.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::trees::text;

/// A fact written for every node of a kind whose text, with no spaces, is the given one.
pub type Spec = (&'static str, String, SpanFacts);

/// One statement of a function, the facts of its nodes and whether the check reports it.
pub struct Case {
    pub code: String,
    pub facts: Vec<Spec>,
    pub reported: bool,
}

pub fn spec(kind: &'static str, written: &str, facts: SpanFacts) -> Spec {
    (kind, written.to_owned(), facts)
}

pub fn case(code: &str, facts: Vec<Spec>, reported: bool) -> Case {
    Case { code: code.to_owned(), facts, reported }
}

pub fn ty(name: &str) -> TypeRef {
    TypeRef::of(name).expect("type")
}

pub fn prim(name: &str) -> TypeRef {
    TypeRef { primitive: true, ..ty(name) }
}

pub fn ty_of(name: &str, arguments: Vec<TypeRef>) -> TypeRef {
    TypeRef { arguments, ..ty(name) }
}

pub fn of_type(held: TypeRef) -> SpanFacts {
    SpanFacts { ty: Some(held), ..SpanFacts::default() }
}

/// The type `held` with `depth` shared references around it.
pub fn refs(depth: usize, held: TypeRef) -> TypeRef {
    (0..depth).fold(held, |inner, _| ty_of("&", vec![inner]))
}

/// A call to a method declared by `declaring`, with the notes.
pub fn calls(declaring: Option<&str>, notes: &[&str]) -> SpanFacts {
    let target = CallTarget { declaring_type: declaring.map(ty), annotations: notes.iter().map(|note| (*note).to_owned()).collect(), ..CallTarget::default() };
    SpanFacts { call: Some(target), ..SpanFacts::default() }
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, wanted: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind && text(node).split_whitespace().collect::<String>() == wanted {
        found.push(node);
    }
    node.children.iter().for_each(|part| collect(part, kind, wanted, found));
}

/// The lines of the places `check` reports in `source`, given the facts of `specs`.
pub fn run(check: &dyn RuleCheck, source: &str, specs: &[Spec]) -> Vec<usize> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let mut facts = BTreeMap::new();
    for (kind, written, known) in specs {
        let wanted: String = written.split_whitespace().collect();
        let mut nodes = Vec::new();
        collect(&tree, kind, &wanted, &mut nodes);
        assert!(!nodes.is_empty(), "no {kind} spelled {wanted} in {source}");
        nodes.into_iter().for_each(|node| {
            facts.insert(UnitTypeFacts::key(&node.span), known.clone());
        });
    }
    let types = UnitTypeFacts::new(facts);
    check.matches_typed(&tree, &unit, &types).iter().filter_map(|found| found.span.map(|span| span.start_line())).collect()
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
