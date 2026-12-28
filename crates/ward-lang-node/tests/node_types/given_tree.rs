//! The facts of a unit read the tree that the caller holds: the unit is not parsed again, and the
//! answer is the one a parse of its own gives.
use super::scenarios::{NodeFrontend, UNIT, project, span};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, TypeFacts};
use ward_analysis_api::domain::types::FactKind;

/// Counts the parses of the unit; the files of the library are parsed too.
#[derive(Default)]
struct Counting {
    parses: AtomicUsize,
}

impl LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.parses.fetch_add(usize::from(unit.path() == UNIT), Ordering::SeqCst);
        NodeFrontend.parse(unit)
    }
}

#[test]
fn facts_over_a_given_tree_parse_nothing_and_answer_as_facts_that_parse() {
    let text = "declare function load(id: number): string;\nconst first = load(1);\n";
    let frontend = Arc::new(Counting::default());
    let facts = project(text).facts_parsing_with(Arc::clone(&frontend) as Arc<dyn LanguageFrontend>);
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, text).unwrap();
    let tree = NodeFrontend.parse(&unit).tree;
    let spans = [span(text, "load(1)")];
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Call]);
    let given = facts.facts_in(&unit, Some(&tree), &spans, &kinds);
    assert_eq!(frontend.parses.load(Ordering::SeqCst), 0);
    assert_eq!(given.type_of(&spans[0]).map(|ty| ty.display()).as_deref(), Some("string"));
    assert_eq!(given.at(&spans[0]), facts.facts_of(&unit, &spans, &kinds).at(&spans[0]));
    assert_eq!(frontend.parses.load(Ordering::SeqCst), 1);
}
