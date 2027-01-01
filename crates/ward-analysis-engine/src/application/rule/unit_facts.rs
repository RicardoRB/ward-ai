//! Asks the type facts of one unit once for all the rules that read the same kinds of fact.
use super::prepared::PreparedRule;
use crate::domain::rule::FactNeed;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{AskedSpans, FactKind, UnitTypeFacts};

/// The rules that share one answer: those that read the same kinds of fact and, when the facts of
/// a span depend on the other spans asked about, ask about the same nodes too.
type Sharing<'r> = (&'r BTreeSet<FactKind>, Option<&'r BTreeSet<String>>);

/// What the rules of one sharing ask, and how many they are.
#[derive(Default)]
struct Answer<'r> {
    node_kinds: BTreeSet<&'r str>,
    rules: usize,
}

/// The spans of the tree that the rules ask about, and the slot of the answer of each sharing.
/// Sharings that ask the same kinds of fact about the same spans have one slot.
struct Asked<'r> {
    spans: Arc<AskedSpans>,
    slot_of: BTreeMap<Sharing<'r>, usize>,
    slots: Vec<Mutex<Slot>>,
}

impl<'r> Asked<'r> {
    fn new(root: &SyntaxNode, answers: &BTreeMap<Sharing<'r>, Answer<'r>>) -> Self {
        let kinds: BTreeSet<&str> = answers.values().flat_map(|answer| answer.node_kinds.iter().copied()).collect();
        let spans = Arc::new(AskedSpans::read(root, &kinds));
        let mut calls: Vec<(&BTreeSet<FactKind>, Vec<Span>)> = Vec::new();
        let mut slots: Vec<Slot> = Vec::new();
        let mut slot_of = BTreeMap::new();
        for (sharing, answer) in answers {
            let call = (sharing.0, spans.of_kinds(answer.node_kinds.iter().copied()));
            let at = calls.iter().position(|other| *other == call).unwrap_or_else(|| {
                calls.push(call);
                slots.push(Slot::default());
                slots.len() - 1
            });
            slots[at].waiting += answer.rules;
            slot_of.insert(*sharing, at);
        }
        Self { spans, slot_of, slots: slots.into_iter().map(Mutex::new).collect() }
    }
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
    asked: OnceLock<Asked<'r>>,
}

impl<'r> UnitFacts<'r> {
    /// The facts of `source` for `rules`, each of which reads them once; nothing is asked yet.
    pub(super) fn new(source: Option<&'r dyn TypeFacts>, rules: impl Iterator<Item = &'r PreparedRule>) -> Self {
        let mut answers: BTreeMap<Sharing<'r>, Answer<'r>> = BTreeMap::new();
        if let Some(facts) = source {
            for need in rules.map(|rule| &rule.need).filter(|need| !need.is_none()) {
                let answer = answers.entry(sharing(facts, need)).or_default();
                answer.node_kinds.extend(need.node_kinds.iter().map(String::as_str));
                answer.rules += 1;
            }
        }
        Self { source, answers, asked: OnceLock::new() }
    }

    /// The source of the facts with every kind that the rules read, when they read any.
    pub(super) fn to_ask(&self) -> Option<(&'r dyn TypeFacts, BTreeSet<FactKind>)> {
        let kinds: BTreeSet<FactKind> = self.answers.keys().flat_map(|(kinds, _)| kinds.iter().copied()).collect();
        self.source.filter(|_| !kinds.is_empty()).map(|source| (source, kinds))
    }

    /// The facts that a rule with `need` asked for, and no fact that only another rule asked for.
    /// A rule that reads types still runs when the frontend has none: every fact is unknown.
    pub(super) fn of(&self, unit: &SourceUnit, root: &SyntaxNode, need: &'r FactNeed) -> UnitTypeFacts {
        let Some(source) = self.source else { return UnitTypeFacts::default() };
        let asked = self.asked.get_or_init(|| Asked::new(root, &self.answers));
        let key = sharing(source, need);
        let (Some(answer), Some(&at)) = (self.answers.get(&key), asked.slot_of.get(&key)) else { return UnitTypeFacts::default() };
        // A lock that a panic left poisoned holds no answer: the next reader asks again.
        let known = asked.slots[at].lock().unwrap_or_else(PoisonError::into_inner).read(|rules| {
            let spans = asked.spans.of_kinds(answer.node_kinds.iter().copied());
            log::trace!("event=unit-facts-asked rules={rules} spans={} kinds={:?}", spans.len(), need.facts);
            (*source.facts_in(unit, Some(root), &spans, &need.facts)).clone().with_project(source.project_properties(unit)).with_build(source.build_targets(unit))
        });
        let alone = answer.node_kinds.len() == need.node_kinds.len();
        if alone { known } else { known.asked_by(&asked.spans, need.node_kinds.iter().map(String::as_str)) }
    }
}

fn sharing<'r>(facts: &dyn TypeFacts, need: &'r FactNeed) -> Sharing<'r> {
    (&need.facts, (!facts.answers_spans_alone()).then_some(&need.node_kinds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(slot: &Mutex<Slot>, ask: impl FnOnce(usize) -> UnitTypeFacts) {
        slot.lock().unwrap_or_else(PoisonError::into_inner).read(ask);
    }

    fn held(slot: &Mutex<Slot>) -> (usize, bool) {
        let slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        (slot.waiting, slot.facts.is_some())
    }

    #[test]
    fn an_answer_whose_asking_panics_is_asked_again_and_dropped_after_its_last_reader() {
        let slot = Mutex::new(Slot { waiting: 2, facts: None });
        let failed = std::thread::scope(|scope| scope.spawn(|| read(&slot, |_| panic!("no facts"))).join());
        assert!(failed.is_err());
        assert_eq!(held(&slot), (2, false), "the failed reader took nothing");
        read(&slot, |_| UnitTypeFacts::default());
        assert_eq!(held(&slot), (1, true));
        read(&slot, |_| panic!("the second reader asks nothing"));
        assert_eq!(held(&slot), (0, false));
    }
}
