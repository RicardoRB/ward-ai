//! The type facts of one file, looked up by span.

use super::facts::{CallTarget, ConstantValue, SpanFacts, TypeMembers};
use super::nullness::{Nullness, nullness_of};
use super::refs::{TypeRef, TypeShape};
use crate::domain::ir::Span;
use std::collections::BTreeMap;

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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UnitTypeFacts {
    facts: BTreeMap<String, SpanFacts>,
}

impl UnitTypeFacts {
    /// Facts by key.
    #[must_use]
    pub const fn new(facts: BTreeMap<String, SpanFacts>) -> Self {
        Self { facts }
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
        self.facts
            .get(&Self::key(span))
            .or_else(|| self.facts.get(&Self::start_key(span)))
            .unwrap_or(&UNKNOWN)
    }

    /// The type of the expression at `span`.
    #[must_use]
    pub fn type_of(&self, span: &Span) -> Option<&TypeRef> {
        self.at(span).ty.as_ref()
    }

    /// The shape of the type at `span`.
    #[must_use]
    pub fn shape_of(&self, span: &Span) -> Option<&TypeShape> {
        self.at(span).shape.as_ref()
    }

    /// The target of the call at `span`.
    #[must_use]
    pub fn call_target(&self, span: &Span) -> Option<&CallTarget> {
        self.at(span).call.as_ref()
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
        self.at(span).members.as_ref()
    }

    /// The constant value at `span`.
    #[must_use]
    pub fn constant(&self, span: &Span) -> Option<&ConstantValue> {
        self.at(span).constant.as_ref()
    }
}
