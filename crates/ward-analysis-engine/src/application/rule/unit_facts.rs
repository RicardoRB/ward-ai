//! Asks the type facts of one unit once for all the rules that read the same kinds of fact.
use super::prepared::PreparedRule;
use crate::domain::rule::FactNeed;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{AskedSpans, FactKind, UnitTypeFacts};

/// The rules that share one answer: those that read the same kinds of fact and, when the facts of
/// a span depend on the other spans asked about, ask about the same nodes too.
type Sharing<'r> = (&'r BTreeSet<FactKind>, Option<&'r BTreeSet<String>>);

/// The answer for the rules that share it, and how many of them have not read it yet.
#[derive(Default)]
struct Answer<'r> {
    node_kinds: BTreeSet<&'r str>,
    waiting: usize,
    facts: Option<UnitTypeFacts>,
}

/// The type facts of one unit for the rules that run on it; an answer is dropped once its last
/// rule read it, and all of them with the unit.
pub(super) struct UnitFacts<'r> {
    source: Option<&'r dyn TypeFacts>,
    answers: BTreeMap<Sharing<'r>, Answer<'r>>,
    spans: Option<Arc<AskedSpans>>,
}

impl<'r> UnitFacts<'r> {
    /// The facts of `source` for `rules`, each of which reads them once; nothing is asked yet.
    pub(super) fn new(source: Option<&'r dyn TypeFacts>, rules: impl Iterator<Item = &'r PreparedRule>) -> Self {
        let mut answers: BTreeMap<Sharing<'r>, Answer<'r>> = BTreeMap::new();
        if let Some(facts) = source {
            for need in rules.map(|rule| &rule.need).filter(|need| !need.is_none()) {
                let answer = answers.entry(sharing(facts, need)).or_default();
                answer.node_kinds.extend(need.node_kinds.iter().map(String::as_str));
                answer.waiting += 1;
            }
        }
        Self { source, answers, spans: None }
    }

    /// The facts that a rule with `need` asked for, and no fact that only another rule asked for.
    /// A rule that reads types still runs when the frontend has none: every fact is unknown.
    pub(super) fn of(&mut self, unit: &SourceUnit, root: &SyntaxNode, need: &'r FactNeed) -> UnitTypeFacts {
        let Some(source) = self.source else { return UnitTypeFacts::default() };
        let spans = Arc::clone(self.spans.get_or_insert_with(|| {
            let asked: BTreeSet<&str> = self.answers.values().flat_map(|answer| answer.node_kinds.iter().copied()).collect();
            Arc::new(AskedSpans::read(root, &asked))
        }));
        let key = sharing(source, need);
        let Some(answer) = self.answers.get_mut(&key) else { return UnitTypeFacts::default() };
        let shared = answer.facts.get_or_insert_with(|| {
            let asked = spans.of_kinds(answer.node_kinds.iter().copied());
            log::trace!("event=unit-facts-asked rules={} spans={} kinds={:?}", answer.waiting, asked.len(), need.facts);
            (*source.facts_of(unit, &asked, &need.facts)).clone().with_project(source.project_properties(unit))
        });
        let alone = answer.node_kinds.len() == need.node_kinds.len();
        let known = shared.clone();
        answer.waiting = answer.waiting.saturating_sub(1);
        if answer.waiting == 0 {
            answer.facts = None;
        }
        if alone { known } else { known.asked_by(&spans, need.node_kinds.iter().map(String::as_str)) }
    }
}

fn sharing<'r>(facts: &dyn TypeFacts, need: &'r FactNeed) -> Sharing<'r> {
    (&need.facts, (!facts.answers_spans_alone()).then_some(&need.node_kinds))
}
