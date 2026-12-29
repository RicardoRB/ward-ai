//! The two parts of a file worked out at the same time give the facts that they give one after the
//! other, and each is worked out when the other is asked (#1406).
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

#[path = "../support/kept.rs"]
mod kept;
use kept::Kept;

const FILES: [(&str, &str); 3] = [
    ("src/lib.rs", "mod a;\nmod b;\nuse std::rc::Rc;\n\npub fn run() -> usize {\n    let held = a::Held(vec![1]);\n    a::Size::size(&held)\n}\n"),
    ("src/a.rs", "pub struct Held(pub Vec<u8>);\npub trait Size { fn size(&self) -> usize; }\nimpl Size for Held { fn size(&self) -> usize { self.0.len() } }\n"),
    ("src/b.rs", "use crate::a::{Held, Size};\n\nfn read(h: Held) -> usize {\n    let n = h.size();\n    n.count_ones() as usize\n}\n"),
];

fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
    found.push(node.span);
    node.children.iter().for_each(|child| spans(child, found));
}

/// The facts of `kinds` at every place of the unit.
fn facts_of(facts: &dyn TypeFacts, unit: &SourceUnit, kinds: &[FactKind]) -> String {
    let mut places = Vec::new();
    spans(&RustFrontend.parse(unit).tree, &mut places);
    let known = facts.facts_of(unit, &places, &kinds.iter().copied().collect());
    places.iter().map(|span| format!("{:?}\n", known.at(span))).collect()
}

/// The typed and then the resolution facts of the file at `edited`, after a load for it alone on
/// `threads` threads, and how many entries the cache gained when the facts of `ahead` were worked
/// ahead of the first ask.
fn asked(threads: usize, edited: usize, ahead: &[FactKind]) -> (String, String, usize) {
    let units: Vec<SourceUnit> = FILES.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Rust, *text).expect("unit")).collect();
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let limit = Arc::new(WorkLimit::new(threads).expect("limit"));
    let cache = Arc::new(Kept::default());
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), limit).with_cache(cache.clone());
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    let unit = &units[edited];
    facts.prefetch_missed(&[unit]);
    let entries = || cache.0.lock().unwrap_or_else(PoisonError::into_inner).len();
    let before = entries();
    facts.work_ahead(unit, &ahead.iter().copied().collect::<BTreeSet<_>>());
    let gained = entries() - before;
    let typed = facts_of(facts.as_ref(), unit, &[FactKind::Type, FactKind::Call, FactKind::Members, FactKind::Constant]);
    (typed, facts_of(facts.as_ref(), unit, &[FactKind::Resolution]), gained)
}

#[test]
fn facts_worked_ahead_on_spare_threads_are_those_that_are_asked_for() {
    let both = [FactKind::Type, FactKind::Resolution];
    for edited in 0..FILES.len() {
        let (typed, resolution, _) = asked(1, edited, &[]);
        assert_eq!(asked(1, edited, &both), (typed.clone(), resolution.clone(), 0), "one thread works ahead of nothing");
        for threads in [2, 4] {
            assert_eq!(asked(threads, edited, &[]), (typed.clone(), resolution.clone(), 0), "no rule reads facts: {threads} threads");
            assert_eq!(asked(threads, edited, &both[..1]), (typed.clone(), resolution.clone(), 1), "{threads} threads");
            assert_eq!(asked(threads, edited, &both), (typed.clone(), resolution.clone(), 2), "{threads} threads");
        }
    }
}
