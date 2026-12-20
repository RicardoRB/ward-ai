//! The accesses of the locals and parameters of one C# body, from the file's scope analysis. A
//! write is ordered at the end of its assignment, so `x = F(x)` reads `x` before it writes it.

use crate::domain::syntax::{ASSIGNMENT_PARTS, contains, has_token, name, sole_descendant};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses};
use ward_analysis_api::domain::scope::{BindingKind, NameReference, ReferenceAccess, UnitScopes};

/// The accesses of one body.
pub struct CSharpAccesses {
    references: Vec<NameReference>,
    body: Span,
    nested: Vec<Span>,
    write_ends: HashMap<usize, usize>,
}

impl CSharpAccesses {
    /// The accesses inside `body` but not inside one of `nested`.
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
            .filter(|b| b.kind == BindingKind::Parameter && contains(parameters, &b.declaration))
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
            && contains(&self.body, &binding.declaration)
            && !self.nested.iter().any(|inner| contains(inner, &reference.span))
    }
}

impl VariableAccesses for CSharpAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found: Vec<(usize, VariableAccess)> = self
            .references
            .iter()
            .filter(|r| contains(&node.span, &r.span) && self.is_local(r))
            .filter_map(|r| {
                let declaration = r.resolved.as_ref()?.declaration;
                let write = r.access == ReferenceAccess::Write;
                let start = r.span.start_offset();
                let key = if write {
                    self.write_ends.get(&start).copied().unwrap_or(r.span.end_offset())
                } else {
                    start
                };
                let kind = if write { AccessKind::Write } else { AccessKind::Read };
                Some((key, VariableAccess { name: r.name.clone(), kind, span: r.span, declaration }))
            })
            .collect();
        found.sort_by_key(|(key, _)| *key);
        found.into_iter().map(|(_, access)| access).collect()
    }
}

/// The end of each initialized declarator and plain assignment, by the start of the name it
/// writes.
pub fn write_ends(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    if node.kind == "local_variable_declarator" && has_token(node, "=") {
        if let Some(found) = name(node) {
            ends.insert(found.span.start_offset(), node.span.end_offset());
        }
    } else if node.kind == "expression"
        && node.children.len() == ASSIGNMENT_PARTS
        && let Some(found) = sole_descendant(&node.children[0], "simple_name").and_then(name)
    {
        ends.insert(found.span.start_offset(), node.span.end_offset());
    }
    for c in &node.children {
        write_ends(c, ends);
    }
}
