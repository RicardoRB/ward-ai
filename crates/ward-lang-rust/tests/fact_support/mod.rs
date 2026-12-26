//! Helpers of the fact-lint tests that write the type facts of a small source by hand: the facts of the
//! nodes whose spelling is given.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::trees::text;

/// A fact written for every node of a kind whose text, with no spaces, is the given one.
pub type Spec = (&'static str, String, SpanFacts);

pub fn spec(kind: &'static str, written: &str, facts: SpanFacts) -> Spec {
    (kind, written.to_owned(), facts)
}

pub fn ty(name: &str) -> TypeRef {
    TypeRef::of(name).expect("type")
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
