//! The type facts of one file, looked up by span.

use super::callables::ProjectCallables;
use super::asked::{AskedSpans, OwnSpans};
use super::facts::{CallTarget, ConstantValue, FieldRef, More, BuildTargets, Lambdas, ProjectProperties, SpanFacts, TypeMembers, TypeReach};
use super::nullness::{Nullness, nullness_of};
use super::refs::{TypeRef, TypeShape};
use crate::domain::ir::Span;
use std::collections::BTreeMap;
use std::sync::Arc;

static UNKNOWN: SpanFacts = SpanFacts {
    ty: None,
    shape: None,
    call: None,
    annotations: Vec::new(),
    constant: None,
    members: None,
    more: More::EMPTY,
};

/// The facts of a file by span key: `line:column-line:column` for an exact span, or the start
/// `line:column` alone for any span that starts there.
#[derive(Debug, Clone, Default)]
pub struct UnitTypeFacts {
    facts: Arc<BTreeMap<String, SpanFacts>>,
    project: Option<Arc<ProjectProperties>>,
    pub(super) callables: Option<Arc<ProjectCallables>>,
    build: Option<Arc<BuildTargets>>,
    /// The spans these facts are restricted to, when they were asked for several rules at once.
    own: Option<OwnSpans>,
}

impl PartialEq for UnitTypeFacts {
    fn eq(&self, other: &Self) -> bool {
        self.visible().eq(other.visible()) && self.project == other.project && self.build == other.build && self.callables == other.callables
    }
}

// Building the facts and reading their entries.
impl UnitTypeFacts {
    /// Facts by key.
    #[must_use]
    pub fn new(facts: BTreeMap<String, SpanFacts>) -> Self {
        Self { facts: Arc::new(facts), project: None, build: None, callables: None, own: None }
    }

    /// These facts, knowing how the project that builds the file is built.
    #[must_use]
    pub fn with_project(mut self, project: Option<ProjectProperties>) -> Self {
        self.project = project.map(Arc::new);
        self
    }

    /// Whether the expression at `span` is a query that a provider translates.
    #[must_use]
    pub fn is_query(&self, span: &Span) -> bool {
        self.facts.get(&Self::key(span)).is_some_and(|facts| facts.more.lambdas == Lambdas::Translated)
    }

    /// What the project that builds the file says about how it is built, when the file belongs to
    /// one and the language reads it; a check that depends on it reports nothing without it.
    #[must_use]
    pub fn project(&self) -> Option<&ProjectProperties> {
        self.project.as_deref()
    }

    /// These facts, knowing what the project of the file is built for.
    #[must_use]
    pub fn with_build(mut self, build: Option<BuildTargets>) -> Self {
        self.build = build.map(Arc::new);
        self
    }

    /// What the project of the file is built for, when the file belongs to one and the language
    /// reads it; a rule that proposes a newer form reports nothing without it.
    #[must_use]
    pub fn build(&self) -> Option<&BuildTargets> {
        self.build.as_deref()
    }

    /// Whether no span has any fact: the resolver gave nothing, or the language has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.visible().next().is_none()
    }

    /// The key of a whole span.
    #[must_use]
    pub fn key(span: &Span) -> String {
        format!(
            "{}:{}-{}:{}",
            span.start_line(),
            span.start_column(),
            span.end_line(),
            span.end_column()
        )
    }

    /// The key of the start of a span.
    #[must_use]
    pub fn start_key(span: &Span) -> String {
        format!("{}:{}", span.start_line(), span.start_column())
    }

    /// The entry of `facts` at the exact key of `span`, found without allocating the key.
    #[must_use]
    pub fn exact_entry<'m, V>(facts: &'m BTreeMap<String, V>, span: &Span) -> Option<(&'m String, &'m V)> {
        use std::fmt::Write;
        let mut key = StackKey { bytes: [0; 64], len: 0 };
        if write!(key, "{}:{}-{}:{}", span.start_line(), span.start_column(), span.end_line(), span.end_column()).is_ok() {
            facts.get_key_value(key.text())
        } else {
            facts.get_key_value(&Self::key(span))
        }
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
        if let Some(found) = self.facts.get(key.text()).filter(|_| self.shows(key.text())) {
            return found;
        }
        key.len = start;
        self.facts.get(key.text()).unwrap_or(&UNKNOWN)
    }

    fn at_owned(&self, span: &Span) -> &SpanFacts {
        let seen = |key: String| self.facts.get(&key).filter(|_| self.shows(&key));
        seen(Self::key(span)).or_else(|| seen(Self::start_key(span))).unwrap_or(&UNKNOWN)
    }
}

// Restricting the facts to what one of several rules asked about.
impl UnitTypeFacts {
    /// These facts as a rule that asked about the nodes of `node_kinds` alone sees them, when they
    /// were asked for all of `spans`: the facts are shared, and those of the other spans hidden.
    #[must_use]
    pub fn asked_by<'k>(mut self, spans: &Arc<AskedSpans>, node_kinds: impl IntoIterator<Item = &'k str>) -> Self {
        self.own = Some(OwnSpans::new(spans, node_kinds));
        self
    }

    fn shows(&self, key: &str) -> bool {
        self.own.as_ref().is_none_or(|own| own.shows(key))
    }

    fn visible(&self) -> impl Iterator<Item = (&String, &SpanFacts)> {
        self.facts.iter().filter(|(key, _)| self.shows(key))
    }
}

// Asking the facts about a node.
impl UnitTypeFacts {
    /// The type of the expression at `span`.
    #[must_use]
    pub fn type_of(&self, span: &Span) -> Option<&TypeRef> {
        self.at(span).ty.as_ref()
    }

    /// The shape of the type at `span`.
    #[must_use]
    pub fn shape_of(&self, span: &Span) -> Option<&TypeShape> {
        self.at(span).shape.as_deref()
    }

    /// The target of the call at `span`.
    #[must_use]
    pub fn call_target(&self, span: &Span) -> Option<&CallTarget> {
        self.at(span).call.as_deref()
    }

    /// The nullness of the declaration at `span`.
    #[must_use]
    pub fn nullness(&self, span: &Span) -> Nullness {
        let known = self.at(span);
        nullness_of(&known.annotations, &known.more.scopes)
    }

    /// The members of the type at `span`.
    #[must_use]
    pub fn members_of(&self, span: &Span) -> Option<&TypeMembers> {
        self.at(span).members.as_deref()
    }

    /// The field that the expression at `span` reads.
    #[must_use]
    pub fn field_of(&self, span: &Span) -> Option<&FieldRef> {
        self.at(span).more.field.as_ref()
    }

    /// What the whole project shows of the type declared at `span`.
    #[must_use]
    pub fn reach_of(&self, span: &Span) -> Option<TypeReach> {
        self.at(span).more.reach
    }

    /// Whether the cast at `span` hides a second cast behind a user-defined explicit conversion.
    #[must_use]
    pub fn hidden_cast(&self, span: &Span) -> bool {
        self.at(span).more.hidden_cast
    }

    /// The constant value at `span`.
    #[must_use]
    pub fn constant(&self, span: &Span) -> Option<&ConstantValue> {
        self.at(span).constant.as_ref()
    }
}

// Asking the facts about a call and the function it reaches.
impl UnitTypeFacts {
    /// Whether the call at `span` needs the array it passes as its variadic argument.
    #[must_use]
    pub fn varargs_array_needed(&self, span: &Span) -> bool {
        self.at(span).more.varargs_array_needed
    }

    /// The type the lambda or method reference at `span` returns.
    #[must_use]
    pub fn function_result(&self, span: &Span) -> Option<&TypeRef> {
        self.at(span).more.function_result.as_ref()
    }

    /// Whether `thrown` at `span` lists every exception the method declares.
    #[must_use]
    pub fn thrown_complete(&self, span: &Span) -> bool {
        self.at(span).more.thrown_complete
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

    #[test]
    fn the_exact_entry_of_a_span_is_found_by_its_key_and_not_by_its_start() {
        let text = "int a = b + c;";
        let whole = Span::from_byte_range(text, 8..13).expect("span");
        let start = Span::from_byte_range(text, 8..9).expect("span");
        let map = BTreeMap::from([(UnitTypeFacts::key(&whole), 1)]);
        assert_eq!(UnitTypeFacts::exact_entry(&map, &whole).map(|(key, value)| (key.as_str(), *value)), Some(("1:9-1:13", 1)));
        assert!(UnitTypeFacts::exact_entry(&map, &start).is_none());
    }
}
