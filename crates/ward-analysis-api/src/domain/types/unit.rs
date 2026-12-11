//! The type facts of one file, looked up by span.

use super::facts::{CallTarget, ConstantValue, SpanFacts, TypeMembers};
use super::nullness::{Nullness, nullness_of};
use super::refs::{TypeRef, TypeShape};
use crate::domain::ir::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

static UNKNOWN: SpanFacts = SpanFacts {
    ty: None,
    shape: None,
    call: None,
    annotations: Vec::new(),
    scopes: Vec::new(),
    overrides: Vec::new(),
    thrown: Vec::new(),
    constant: None,
    members: None,
};

/// The facts of a file by span key: `line:column-line:column` for an exact span, or the start
/// `line:column` alone for any span that starts there.
#[derive(Debug, Clone, Default)]
pub struct UnitTypeFacts {
    facts: Arc<BTreeMap<String, SpanFacts>>,
    unknown: Option<Arc<Mutex<BTreeSet<Span>>>>,
}

impl PartialEq for UnitTypeFacts {
    fn eq(&self, other: &Self) -> bool {
        self.facts == other.facts
    }
}

impl UnitTypeFacts {
    /// Facts by key.
    #[must_use]
    pub fn new(facts: BTreeMap<String, SpanFacts>) -> Self {
        Self { facts: Arc::new(facts), unknown: None }
    }

    /// Whether no span has any fact: the resolver gave nothing, or the language has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// The same facts with a record of the spans a check asks about and finds unknown (#1030).
    #[must_use]
    pub fn recording(&self) -> Self {
        Self { facts: Arc::clone(&self.facts), unknown: Some(Arc::default()) }
    }

    /// The spans asked about while recording whose fact was unknown, in source order.
    #[must_use]
    pub fn unknown_spans(&self) -> Vec<Span> {
        self.unknown.as_ref().map_or_else(Vec::new, |seen| {
            seen.lock().map_or_else(|poisoned| poisoned.into_inner().iter().copied().collect(), |set| set.iter().copied().collect())
        })
    }

    fn miss(&self, span: &Span) {
        if let Some(seen) = &self.unknown {
            let mut set = seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            set.insert(*span);
        }
    }

    fn known<'a, T>(&self, span: &Span, fact: Option<&'a T>) -> Option<&'a T> {
        if fact.is_none() {
            self.miss(span);
        }
        fact
    }

    /// The key of a whole span.
    #[must_use]
    pub fn key(span: &Span) -> String {
        format!(
            "{}-{}:{}",
            Self::start_key(span),
            span.end_line(),
            span.end_column()
        )
    }

    /// The key of the start of a span.
    #[must_use]
    pub fn start_key(span: &Span) -> String {
        format!("{}:{}", span.start_line(), span.start_column())
    }

    /// The facts of a span: those of its exact key, else those of its start, else none.
    #[must_use]
    pub fn at(&self, span: &Span) -> &SpanFacts {
        use std::fmt::Write;
        // Looked up many times for each span while a check solves a body, so the keys are written
        // to the stack instead of allocated; a span too long for the buffer takes the owned keys.
        let mut key = StackKey { bytes: [0; 64], len: 0 };
        let start = write!(key, "{}:{}", span.start_line(), span.start_column()).is_ok().then_some(key.len);
        let Some(start) = start.filter(|_| write!(key, "-{}:{}", span.end_line(), span.end_column()).is_ok()) else {
            return self.at_owned(span);
        };
        if let Some(found) = self.facts.get(key.text()) {
            return found;
        }
        key.len = start;
        self.facts.get(key.text()).unwrap_or_else(|| {
            self.miss(span);
            &UNKNOWN
        })
    }

    fn at_owned(&self, span: &Span) -> &SpanFacts {
        self.facts.get(&Self::key(span)).or_else(|| self.facts.get(&Self::start_key(span))).unwrap_or_else(|| {
            self.miss(span);
            &UNKNOWN
        })
    }

    /// The type of the expression at `span`.
    #[must_use]
    pub fn type_of(&self, span: &Span) -> Option<&TypeRef> {
        self.known(span, self.at(span).ty.as_ref())
    }

    /// The shape of the type at `span`.
    #[must_use]
    pub fn shape_of(&self, span: &Span) -> Option<&TypeShape> {
        self.known(span, self.at(span).shape.as_ref())
    }

    /// The target of the call at `span`.
    #[must_use]
    pub fn call_target(&self, span: &Span) -> Option<&CallTarget> {
        self.known(span, self.at(span).call.as_ref())
    }

    /// The nullness of the declaration at `span`.
    #[must_use]
    pub fn nullness(&self, span: &Span) -> Nullness {
        let known = self.at(span);
        nullness_of(&known.annotations, &known.scopes)
    }

    /// The members of the type at `span`.
    #[must_use]
    pub fn members_of(&self, span: &Span) -> Option<&TypeMembers> {
        self.known(span, self.at(span).members.as_deref())
    }

    /// The constant value at `span`.
    #[must_use]
    pub fn constant(&self, span: &Span) -> Option<&ConstantValue> {
        self.known(span, self.at(span).constant.as_ref())
    }
}

/// A span key written to the stack.
struct StackKey {
    bytes: [u8; 64],
    len: usize,
}

impl StackKey {
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}

impl std::fmt::Write for StackKey {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let end = self.len + text.len();
        self.bytes.get_mut(self.len..end).ok_or(std::fmt::Error)?.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_handle_keeps_the_spans_asked_about_and_unknown() {
        let text = "int a = b + c;";
        let known = Span::from_byte_range(text, 8..9).expect("span");
        let unknown = Span::from_byte_range(text, 12..13).expect("span");
        let fact = SpanFacts { ty: TypeRef::of("int").ok(), ..SpanFacts::default() };
        let facts = UnitTypeFacts::new(BTreeMap::from([(UnitTypeFacts::start_key(&known), fact)]));
        let recording = facts.recording();
        assert!(recording.type_of(&known).is_some() && recording.type_of(&unknown).is_none());
        assert_eq!(recording.unknown_spans(), [unknown]);
        assert!(facts.type_of(&unknown).is_none() && facts.unknown_spans().is_empty());
        assert!(!facts.is_empty() && UnitTypeFacts::default().is_empty());
    }

    #[test]
    fn a_span_finds_its_exact_facts_before_the_facts_of_its_start() {
        let text = "int a = b + c;";
        let whole = Span::from_byte_range(text, 8..13).expect("span");
        let start = Span::from_byte_range(text, 8..9).expect("span");
        let fact = |name: &str| SpanFacts { annotations: vec![name.to_owned()], ..SpanFacts::default() };
        let facts = UnitTypeFacts::new(BTreeMap::from([
            (UnitTypeFacts::key(&whole), fact("whole")),
            (UnitTypeFacts::start_key(&whole), fact("start")),
        ]));
        assert_eq!(facts.at(&whole).annotations, ["whole"]);
        assert_eq!(facts.at(&start).annotations, ["start"]);
        assert!(facts.at(&Span::from_byte_range(text, 0..3).expect("span")).annotations.is_empty());
    }
}
