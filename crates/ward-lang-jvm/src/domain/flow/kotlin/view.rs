//! What the accesses and sites of one added node may show, and the synthetic values the
//! lowering writes and reads to join split expressions.

use super::syntax::{contains, span, start_of};
use ward_analysis_api::domain::ir::{AccessKind, Span, VariableAccess};

/// The part of a node the next access and site queries see.
#[derive(Debug, Clone)]
pub(super) struct View {
    hidden: Vec<Span>,
    only: Option<Span>,
    reads: bool,
    writes: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            hidden: Vec::new(),
            only: None,
            reads: true,
            writes: true,
        }
    }
}

impl View {
    /// Shows only `within` (everything when none) without `hidden`, and the access kinds given.
    pub(super) fn narrow(&mut self, hidden: Vec<Span>, within: Option<Span>, reads: bool, writes: bool) {
        *self = Self {
            hidden,
            only: within,
            reads,
            writes,
        };
    }

    /// Shows nothing.
    pub(super) fn show_nothing(&mut self) {
        self.narrow(Vec::new(), Some(Span::NOWHERE), false, false);
    }

    /// Shows everything again.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether a site or access at `place` is shown.
    pub(super) fn shows(&self, place: Span) -> bool {
        self.only.is_none_or(|only| contains(only, place))
            && !self.hidden.iter().any(|inner| contains(*inner, place))
    }

    /// Whether `access` is shown.
    pub(super) fn shows_access(&self, access: &VariableAccess) -> bool {
        let kind = if access.kind == AccessKind::Write {
            self.writes
        } else {
            self.reads
        };
        kind && self.shows(access.span)
    }
}

/// The synthetic variable that carries the value of a split part to the node that uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Carried {
    pub(super) name: String,
    pub(super) declaration: Span,
}

impl Carried {
    /// The carrier of `kind` for the part at `part`.
    pub(super) fn of(kind: &str, part: Span) -> Self {
        Self {
            name: format!("${kind}@{}", part.start_offset()),
            declaration: part,
        }
    }

    /// The write of the value at the start of `node`.
    pub(super) fn write(&self, node: Span) -> VariableAccess {
        VariableAccess {
            name: self.name.clone().into(),
            kind: AccessKind::Write,
            span: start_of(node),
            declaration: self.declaration,
        }
    }

    /// The read of the value at `place`.
    pub(super) fn read(&self, place: Span) -> VariableAccess {
        VariableAccess {
            name: self.name.clone().into(),
            kind: AccessKind::Read,
            span: place,
            declaration: self.declaration,
        }
    }
}

/// `node` grown by one column to the left, so a node over it starts before its parts.
pub(super) fn widened(node: Span) -> Span {
    span(
        (
            node.start_line(),
            node.start_column().saturating_sub(1).max(1),
            node.start_offset().saturating_sub(1),
        ),
        (node.end_line(), node.end_column(), node.end_offset()),
        node,
    )
}
