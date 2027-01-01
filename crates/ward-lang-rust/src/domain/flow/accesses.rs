//! The variable accesses of a lowered node: the reads and writes of the locals of one body, with a
//! write ordered at the end of the statement that makes it, and a use inside a closure as a capture.
use super::values::{BOUND, JOINED};
use crate::domain::trees::{child, find, is_token};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses};
use ward_analysis_api::domain::scope::{BindingKind, NameReference, ReferenceAccess, UnitScopes};

/// Bodies that run later than the code around them.
pub(super) const DEFERRED: [&str; 2] = ["closureExpression", "asyncBlockExpression"];
const OPERATION: usize = 3;

/// The spans the lowering already lowered as structured nodes, shared with the flow sites.
pub(super) type Lowered = Rc<RefCell<Vec<Span>>>;

pub(super) struct RustAccesses {
    pub(super) references: Rc<[NameReference]>,
    pub(super) body: Span,
    pub(super) nested: Vec<Span>,
    pub(super) write_ends: Rc<HashMap<usize, usize>>,
    pub(super) lowered: Lowered,
}

impl VariableAccesses for RustAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        match node.children.as_slice() {
            [value, pattern] if node.kind == BOUND => self.bound(node.span, value, pattern),
            _ => self.within(node),
        }
    }
}

impl RustAccesses {
    /// The reads of `value`, then the writes of the names of `pattern` that are read. A pattern after
    /// its value, as that of a `match` arm, writes where `node` starts, before the sources of the value;
    /// its names are bound only when nothing else writes them.
    fn bound(&self, node: Span, value: &SyntaxNode, pattern: &SyntaxNode) -> Vec<VariableAccess> {
        let after = pattern.span.start_offset() > value.span.start_offset();
        let mut found = if value.kind == JOINED {
            value.children.iter().flat_map(|source| self.within(source)).collect()
        } else {
            self.within(value)
        };
        // the subject of a `match` makes its own writes where it is evaluated
        found.retain(|access| !after || access.kind != AccessKind::Write);
        for mut write in self.within(pattern) {
            if write.kind != AccessKind::Write || after && !self.only_read(write.declaration) {
                continue;
            }
            if after {
                write.span = Span::new(
                    node.start_line(),
                    node.start_column(),
                    node.start_line(),
                    node.start_column(),
                    node.start_offset(),
                    node.start_offset(),
                )
                .unwrap_or(write.span);
            }
            found.push(write);
        }
        found
    }

    fn only_read(&self, declaration: Span) -> bool {
        let uses = self.references.iter().filter(|r| r.resolved.as_ref().is_some_and(|b| b.declaration == declaration));
        let writes = uses.clone().filter(|r| r.access == ReferenceAccess::Write).count();
        writes == 1 && uses.count() > writes
    }

    fn within(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let span = node.span;
        let mut closures = Vec::new();
        closure_spans(node, &mut closures);
        let first = self
            .references
            .partition_point(|r| r.span.start_offset() < span.start_offset());
        let mut found: Vec<(usize, VariableAccess)> = self.references[first..]
            .iter()
            .take_while(|r| r.span.start_offset() < span.end_offset())
            .filter(|r| contains(span, r.span) && self.is_local(r))
            .filter_map(|r| self.keyed(r, &closures))
            .collect();
        found.sort_by_key(|(key, _)| *key);
        found.into_iter().map(|(_, access)| access).collect()
    }

    fn keyed(&self, reference: &NameReference, closures: &[Span]) -> Option<(usize, VariableAccess)> {
        let binding = reference.resolved.as_ref()?;
        let write = reference.access == ReferenceAccess::Write;
        let around: Vec<&Span> = closures
            .iter()
            .filter(|c| contains(**c, reference.span))
            .collect();
        let captured = !around.is_empty();
        if write && self.lowered.borrow().iter().any(|s| contains(*s, reference.span)) {
            return None;
        }
        if captured && (write || around.iter().any(|c| contains(**c, binding.declaration))) {
            return None;
        }
        let kind = if captured {
            AccessKind::Capture
        } else if write {
            AccessKind::Write
        } else {
            AccessKind::Read
        };
        let start = reference.span.start_offset();
        let key = if write {
            self.write_ends
                .get(&start)
                .copied()
                .unwrap_or(reference.span.end_offset())
        } else {
            start
        };
        let access = VariableAccess {
            name: reference.name.clone().into(),
            kind,
            span: reference.span,
            declaration: binding.declaration,
        };
        Some((key, access))
    }

    fn is_local(&self, reference: &NameReference) -> bool {
        let Some(binding) = reference.resolved.as_ref() else {
            return false;
        };
        reference.access != ReferenceAccess::Delete
            && matches!(
                binding.kind,
                BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter
            )
            && contains(self.body, binding.declaration)
            && !self.nested.iter().any(|inner| contains(*inner, reference.span))
    }
}

/// The parameters declared inside `parameters`, as the accesses of the entry block. A `self`
/// receiver is none: a call passes it no argument, and the graph's arity does not count it.
pub(super) fn parameters(scopes: &UnitScopes, parameters: Span) -> Vec<VariableAccess> {
    scopes
        .bindings()
        .into_iter()
        .filter(|b| b.kind == BindingKind::Parameter && b.name != "self" && contains(parameters, b.declaration))
        .map(|b| VariableAccess {
            name: b.name.clone().into(),
            kind: AccessKind::Parameter,
            span: b.declaration,
            declaration: b.declaration,
        })
        .collect()
}

fn closure_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        out.push(node.span);
    }
    node.children.iter().for_each(|c| closure_spans(c, out));
}

/// Whether `inner` lies inside `outer`.
pub(super) fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// Where each write of the file takes effect: the offset of the written name to the end of the
/// `let`, assignment or `for` header that writes it.
pub(super) fn write_ends(tree: &SyntaxNode) -> HashMap<usize, usize> {
    let mut ends = HashMap::new();
    collect_ends(tree, &mut ends);
    ends
}

fn collect_ends(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    match node.kind.as_str() {
        "letStatement" => names(child(node, "patternNoTopAlt"), node.span.end_offset(), ends),
        "iteratorLoopExpression" => {
            if let Some(iterable) = child(node, "expression") {
                names(child(node, "pattern"), iterable.span.end_offset(), ends);
            }
        }
        "expression" => expression_end(node, ends),
        _ => {}
    }
    node.children.iter().for_each(|c| collect_ends(c, ends));
}

fn expression_end(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    let parts = &node.children;
    if parts.first().is_some_and(|p| is_token(p, "'let'")) {
        names(child(node, "pattern"), node.span.end_offset(), ends);
    } else if parts.len() == OPERATION
        && (is_token(&parts[1], "'='") || parts[1].kind == "compoundAssignOperator")
        && parts[0].children.len() == 1
        && let Some(identifier) = find(&parts[0], "identifier")
    {
        ends.insert(identifier.span.start_offset(), node.span.end_offset());
    }
}

fn names(pattern: Option<&SyntaxNode>, end: usize, ends: &mut HashMap<usize, usize>) {
    let Some(pattern) = pattern else {
        return;
    };
    if pattern.kind == "identifierPattern"
        && let Some(identifier) = child(pattern, "identifier")
    {
        ends.insert(identifier.span.start_offset(), end);
    }
    pattern.children.iter().for_each(|c| names(Some(c), end, ends));
}
