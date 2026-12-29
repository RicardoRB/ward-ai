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
                name: b.name.as_str().into(),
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
                name: r.name.as_str().into(),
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
    use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, ScopeKind};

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

    fn syntax_node(body: Span) -> SyntaxNode {
        SyntaxNode::leaf("body".to_owned(), body)
    }

    /// A function whose parameters lie in `0..10`: `p` and the variable `outer` live outside its body
    /// `10..100`, the variable `x`, the parameter `q` and the function `f` inside it.
    fn function_scopes() -> UnitScopes {
        let mut builder = ScopeBuilder::new(span(0, 100), ClassScopes::Visible);
        let none = std::collections::BTreeSet::new;
        builder.declare("outer", BindingKind::Variable, span(6, 7), none());
        builder.open(ScopeKind::Function, span(0, 100));
        builder.declare("p", BindingKind::Parameter, span(2, 3), none());
        builder.declare("x", BindingKind::Variable, span(12, 13), none());
        builder.declare("f", BindingKind::Function, span(14, 15), none());
        builder.declare("q", BindingKind::Parameter, span(16, 17), none());
        builder.reference("x", span(20, 21), ReferenceAccess::Read);
        builder.reference("x", span(30, 31), ReferenceAccess::Write);
        builder.reference("x", span(35, 36), ReferenceAccess::Read);
        builder.reference("x", span(55, 56), ReferenceAccess::Read);
        builder.reference("x", span(70, 71), ReferenceAccess::Delete);
        builder.reference("f", span(72, 73), ReferenceAccess::Read);
        builder.reference("outer", span(74, 75), ReferenceAccess::Read);
        builder.reference("missing", span(76, 77), ReferenceAccess::Read);
        builder.reference("q", span(80, 81), ReferenceAccess::Read);
        builder.close();
        builder.build()
    }

    fn accesses() -> ScopedAccesses {
        let write_ends = HashMap::from([(30, 40)]);
        ScopedAccesses::new(&function_scopes(), span(10, 100), vec![span(50, 60)], write_ends)
    }

    /// The `kind@start` of each access inside the node over `from..to`.
    fn found(from: usize, to: usize) -> Vec<String> {
        accesses()
            .of(&syntax_node(span(from, to)))
            .iter()
            .map(|a| format!("{}:{:?}@{}", a.name, a.kind, a.span.start_offset()))
            .collect()
    }

    #[test]
    fn the_parameters_are_the_parameter_bindings_declared_inside_the_given_span() {
        let entry = ScopedAccesses::parameters(&function_scopes(), &span(0, 10));
        let names: Vec<&str> = entry.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["p"]);
        assert_eq!(entry[0].kind, AccessKind::Parameter);
        assert_eq!(entry[0].span, span(2, 3));
        assert_eq!(entry[0].declaration, span(2, 3));
    }

    #[test]
    fn only_reads_and_writes_of_locals_outside_nested_bodies_are_accesses_ordered_by_effect() {
        // the write at 30 takes effect at 40, after the read at 35; the deleted, nested, function,
        // outer and unresolved references are no accesses
        assert_eq!(
            found(0, 100),
            ["x:Read@20", "x:Read@35", "x:Write@30", "q:Read@80"]
        );
    }

    #[test]
    fn an_access_must_lie_inside_the_node_and_be_a_local() {
        assert_eq!(found(0, 50), ["x:Read@20", "x:Read@35", "x:Write@30"]);
        assert_eq!(found(60, 100), ["q:Read@80"]);
    }
}
