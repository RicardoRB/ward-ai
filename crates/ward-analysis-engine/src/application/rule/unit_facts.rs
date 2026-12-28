//! Asks the type facts of one unit once for all the rules that read the same kinds of fact.
use super::prepared::PreparedRule;
use crate::domain::rule::FactNeed;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{AskedSpans, FactKind, UnitTypeFacts};

/// The rules that share one answer: those that read the same kinds of fact and, when the facts of
/// a span depend on the other spans asked about, ask about the same nodes too.
type Sharing<'r> = (&'r BTreeSet<FactKind>, Option<&'r BTreeSet<String>>);

/// The answer for the rules that share it.
#[derive(Default)]
struct Answer<'r> {
    node_kinds: BTreeSet<&'r str>,
    slot: Mutex<Slot>,
}

/// How many rules have not read an answer yet, and the answer while one still has to.
#[derive(Default)]
struct Slot {
    waiting: usize,
    facts: Option<UnitTypeFacts>,
}

impl Slot {
    /// The answer, asked for by the first reader and dropped after the last.
    fn read(&mut self, ask: impl FnOnce(usize) -> UnitTypeFacts) -> UnitTypeFacts {
        let waiting = self.waiting;
        let known = self.facts.get_or_insert_with(|| ask(waiting)).clone();
        self.waiting = waiting.saturating_sub(1);
        if self.waiting == 0 {
            self.facts = None;
        }
        known
    }
}

/// The type facts of one unit for the rules that run on it, also when they run in groups on several
/// threads: a group that needs an answer another is asking for waits for it, so each is worked out
/// and held once. An answer is dropped once its last rule read it, and all of them with the unit.
pub(super) struct UnitFacts<'r> {
    source: Option<&'r dyn TypeFacts>,
    answers: BTreeMap<Sharing<'r>, Answer<'r>>,
    spans: OnceLock<Arc<AskedSpans>>,
}

impl<'r> UnitFacts<'r> {
    /// The facts of `source` for `rules`, each of which reads them once; nothing is asked yet.
    pub(super) fn new(source: Option<&'r dyn TypeFacts>, rules: impl Iterator<Item = &'r PreparedRule>) -> Self {
        let mut answers: BTreeMap<Sharing<'r>, Answer<'r>> = BTreeMap::new();
        if let Some(facts) = source {
            for need in rules.map(|rule| &rule.need).filter(|need| !need.is_none()) {
                let answer = answers.entry(sharing(facts, need)).or_default();
                answer.node_kinds.extend(need.node_kinds.iter().map(String::as_str));
                answer.slot.get_mut().unwrap_or_else(PoisonError::into_inner).waiting += 1;
            }
        }
        Self { source, answers, spans: OnceLock::new() }
    }

    /// The facts that a rule with `need` asked for, and no fact that only another rule asked for.
    /// A rule that reads types still runs when the frontend has none: every fact is unknown.
    pub(super) fn of(&self, unit: &SourceUnit, root: &SyntaxNode, need: &'r FactNeed) -> UnitTypeFacts {
        let Some(source) = self.source else { return UnitTypeFacts::default() };
        let spans = self.spans(root);
        let Some(answer) = self.answers.get(&sharing(source, need)) else { return UnitTypeFacts::default() };
        // A lock that a panic left poisoned holds no answer: the next reader asks again.
        let known = answer.slot.lock().unwrap_or_else(PoisonError::into_inner).read(|rules| {
            let asked = spans.of_kinds(answer.node_kinds.iter().copied());
            log::trace!("event=unit-facts-asked rules={rules} spans={} kinds={:?}", asked.len(), need.facts);
            (*source.facts_of(unit, &asked, &need.facts)).clone().with_project(source.project_properties(unit))
        });
        let alone = answer.node_kinds.len() == need.node_kinds.len();
        if alone { known } else { known.asked_by(spans, need.node_kinds.iter().map(String::as_str)) }
    }

    /// The spans that any rule of the unit asks about, found once.
    fn spans(&self, root: &SyntaxNode) -> &Arc<AskedSpans> {
        self.spans.get_or_init(|| {
            let asked: BTreeSet<&str> = self.answers.values().flat_map(|answer| answer.node_kinds.iter().copied()).collect();
            Arc::new(AskedSpans::read(root, &asked))
        })
    }
}

fn sharing<'r>(facts: &dyn TypeFacts, need: &'r FactNeed) -> Sharing<'r> {
    (&need.facts, (!facts.answers_spans_alone()).then_some(&need.node_kinds))
}
