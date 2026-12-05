//! The accesses of the locals and parameters of one Swift body, from the file's scope analysis, as
//! `SwiftAccesses` finds them. A write is ordered at the end of its binding or assignment.

use super::syntax::contains;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses};
use ward_analysis_api::domain::scope::{BindingKind, NameReference, ReferenceAccess, UnitScopes};

/// The accesses of one body.
pub struct SwiftAccesses {
    references: Vec<NameReference>,
    body: Span,
    nested: Vec<Span>,
    write_ends: HashMap<usize, usize>,
}

impl SwiftAccesses {
    /// The accesses inside `body` but not inside one of `nested`.
    pub fn new(scopes: &UnitScopes, body: Span, nested: Vec<Span>, write_ends: HashMap<usize, usize>) -> Self {
        Self { references: scopes.references().to_vec(), body, nested, write_ends }
    }

    /// The parameters declared in `parameters`, bound at the entry of the body.
    pub fn parameters(scopes: &UnitScopes, parameters: &Span) -> Vec<VariableAccess> {
        scopes
            .bindings()
            .into_iter()
            .filter(|b| b.kind == BindingKind::Parameter && contains(parameters, &b.declaration))
            .map(|b| VariableAccess { name: b.name.clone(), kind: AccessKind::Parameter, span: b.declaration, declaration: b.declaration })
            .collect()
    }

    fn is_local(&self, reference: &NameReference) -> bool {
        let Some(binding) = &reference.resolved else { return false };
        reference.access != ReferenceAccess::Delete
            && matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter)
            && contains(&self.body, &binding.declaration)
            && !self.nested.iter().any(|inner| contains(inner, &reference.span))
    }
}

impl VariableAccesses for SwiftAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found: Vec<(usize, VariableAccess)> = self
            .references
            .iter()
            .filter(|r| contains(&node.span, &r.span) && self.is_local(r))
            .filter_map(|r| {
                let declaration = r.resolved.as_ref()?.declaration;
                let write = r.access == ReferenceAccess::Write;
                let start = r.span.start_offset();
                let key = if write { self.write_ends.get(&start).copied().unwrap_or(r.span.end_offset()) } else { start };
                let kind = if write { AccessKind::Write } else { AccessKind::Read };
                Some((key, VariableAccess { name: r.name.clone(), kind, span: r.span, declaration }))
            })
            .collect();
        found.sort_by_key(|(key, _)| *key);
        found.into_iter().map(|(_, access)| access).collect()
    }
}
