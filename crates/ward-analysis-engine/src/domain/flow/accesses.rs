//! The accesses of the locals and parameters of one body, from the file's scope analysis, shared
//! by the languages whose bodies lower to a control-flow graph. A write is ordered at the end of
//! its assignment or binding, so `x = f(x)` reads `x` before it writes it.

use std::collections::HashMap;
use ward_analysis_api::domain::ir::{
    AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses,
};
use ward_analysis_api::domain::scope::{BindingKind, NameReference, ReferenceAccess, UnitScopes};

/// The accesses of one body.
pub struct ScopedAccesses {
    references: Vec<NameReference>,
    body: Span,
    nested: Vec<Span>,
    write_ends: HashMap<usize, usize>,
}

impl ScopedAccesses {
    /// The accesses inside `body` but not inside one of `nested`; `write_ends` maps the start of a
    /// written name to the offset where its write takes effect.
    #[must_use]
    pub fn new(
        scopes: &UnitScopes,
        body: Span,
        nested: Vec<Span>,
        write_ends: HashMap<usize, usize>,
    ) -> Self {
        Self {
            references: scopes.references().to_vec(),
            body,
            nested,
            write_ends,
        }
    }

    /// The parameters declared in `parameters`, bound at the entry of the body.
    #[must_use]
    pub fn parameters(scopes: &UnitScopes, parameters: &Span) -> Vec<VariableAccess> {
        scopes
            .bindings()
            .into_iter()
            .filter(|b| b.kind == BindingKind::Parameter && covers(parameters, &b.declaration))
            .map(|b| VariableAccess {
                name: b.name.clone(),
                kind: AccessKind::Parameter,
                span: b.declaration,
                declaration: b.declaration,
            })
            .collect()
    }

    fn is_local(&self, reference: &NameReference) -> bool {
        let Some(binding) = &reference.resolved else {
            return false;
        };
        reference.access != ReferenceAccess::Delete
            && matches!(
                binding.kind,
                BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter
            )
            && covers(&self.body, &binding.declaration)
            && !self.nested.iter().any(|inner| covers(inner, &reference.span))
    }

    /// The access a local reference makes, with the offset that orders it: a write counts where
    /// its statement ends, a read where the name starts.
    fn ordered_access(&self, r: &NameReference) -> Option<(usize, VariableAccess)> {
        let declaration = r.resolved.as_ref()?.declaration;
        let write = r.access == ReferenceAccess::Write;
        let start = r.span.start_offset();
        let key = if write {
            self.write_ends
                .get(&start)
                .copied()
                .unwrap_or(r.span.end_offset())
        } else {
            start
        };
        let kind = if write {
            AccessKind::Write
        } else {
            AccessKind::Read
        };
        Some((
            key,
            VariableAccess {
                name: r.name.clone(),
                kind,
                span: r.span,
                declaration,
            },
        ))
    }
}

impl VariableAccesses for ScopedAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found: Vec<(usize, VariableAccess)> = self
            .references
            .iter()
            .filter(|r| covers(&node.span, &r.span) && self.is_local(r))
            .filter_map(|r| self.ordered_access(r))
            .collect();
        found.sort_by_key(|(key, _)| *key);
        found.into_iter().map(|ordered| ordered.1).collect()
    }
}

/// Whether `inner` lies within `outer`.
const fn covers(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> Span {
        Span::new(1, start + 1, 1, end + 1, start, end).expect("a valid span")
    }

    #[test]
    fn a_span_covers_itself_and_what_lies_within_it_only() {
        let outer = span(2, 10);
        assert!(covers(&outer, &outer));
        assert!(covers(&outer, &span(4, 6)));
        assert!(!covers(&outer, &span(8, 12)));
        assert!(!covers(&span(4, 6), &outer));
    }
}
