//! Bindings of patterns, loops and catch clauses, and the reads a shadowing declaration makes of the
//! outer name, as `SwiftScopePatterns` and `SwiftScopeShadows` record them.
use super::{IDENTIFIER, Walk, child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess, ScopeKind};

const IDENTIFIER_PATTERN: &str = "identifier_pattern";
const PATTERN: &str = "pattern";
const INITIALIZER: &str = "initializer";

fn binding_kind(node: &SyntaxNode) -> BindingKind {
    if node.children.first().is_some_and(|first| text(first) == "var") { BindingKind::Variable } else { BindingKind::Constant }
}

/// Whether `node` holds a plain read of `name`.
fn reads(node: &SyntaxNode, name: &str) -> bool {
    if node.kind == "primary_expression"
        && let [only] = node.children.as_slice()
        && only.kind == IDENTIFIER
    {
        return text(only) == name;
    }
    node.children.iter().any(|c| reads(c, name))
}

fn bound_names<'a>(node: &'a SyntaxNode, into: &mut Vec<&'a SyntaxNode>) {
    if node.kind == IDENTIFIER_PATTERN {
        into.extend(child(node, IDENTIFIER));
        return;
    }
    node.children.iter().for_each(|c| bound_names(c, into));
}

fn pattern_name(pattern: &SyntaxNode) -> Option<&SyntaxNode> {
    child(pattern, IDENTIFIER_PATTERN).and_then(|identifier| child(identifier, IDENTIFIER))
}

/// The statements that bind patterns.
impl Walk {
    pub(super) fn pattern_initializer(&mut self, node: &SyntaxNode) {
        node.children.iter().filter(|c| c.kind == INITIALIZER).for_each(|c| self.visit(c));
        let initialized = child(node, INITIALIZER).is_some();
        if let Some(pattern) = child(node, PATTERN) {
            self.shadow_read(node, pattern);
            self.pattern(pattern, true, initialized);
        }
    }

    pub(super) fn optional_binding(&mut self, node: &SyntaxNode) {
        node.children.iter().filter(|c| c.kind == INITIALIZER).for_each(|c| self.visit(c));
        if child(node, INITIALIZER).is_none() {
            self.shorthand_read(node);
        } else if let Some(pattern) = child(node, PATTERN) {
            self.shadow_read(node, pattern);
        }
        let outer = std::mem::replace(&mut self.declaring, binding_kind(node));
        if let Some(pattern) = child(node, PATTERN) {
            self.pattern(pattern, true, true);
        }
        self.declaring = outer;
    }

    pub(super) fn case_condition(&mut self, node: &SyntaxNode) {
        let (Some(initializer), Some(pattern)) = (child(node, INITIALIZER), child(node, PATTERN)) else {
            self.generic(node);
            return;
        };
        self.visit(initializer);
        let mut names = Vec::new();
        bound_names(pattern, &mut names);
        for name in names.into_iter().filter(|name| reads(initializer, &text(name))) {
            self.read_before(name);
        }
        self.visit(pattern);
    }

    pub(super) fn for_in(&mut self, node: &SyntaxNode) {
        // The sequence is read where the loop is, so `for item in item` reads the outer `item`.
        node.children.iter().filter(|c| c.kind == "expression").for_each(|c| self.visit(c));
        self.open(ScopeKind::Block, node);
        let outer = std::mem::replace(&mut self.declaring, BindingKind::Variable);
        if let Some(pattern) = child(node, PATTERN) {
            self.pattern(pattern, true, true);
        }
        self.declaring = outer;
        node.children.iter().filter(|c| c.kind != PATTERN && c.kind != "expression").for_each(|c| self.visit(c));
        self.close();
    }

    pub(super) fn catch_clause(&mut self, node: &SyntaxNode) {
        self.open(ScopeKind::Block, node);
        if child(node, PATTERN).is_none() {
            self.builder.declare("error", BindingKind::Parameter, node.span, std::collections::BTreeSet::new());
        }
        self.generic(node);
        self.close();
    }

    pub(super) fn pattern(&mut self, node: &SyntaxNode, binding: bool, written: bool) {
        match node.kind.as_str() {
            IDENTIFIER_PATTERN => self.identifier_pattern(node, binding, written, false),
            "value_binding_pattern" => self.value_binding(node),
            "tuple_pattern" => node.children.iter().for_each(|c| self.tuple(c, binding, written)),
            _ => node.children.iter().for_each(|c| self.pattern_part(c, binding, written)),
        }
    }
}

/// The parts of a pattern.
impl Walk {
    fn tuple(&mut self, node: &SyntaxNode, binding: bool, written: bool) {
        if node.kind == IDENTIFIER_PATTERN {
            self.identifier_pattern(node, binding, written, true);
        } else if node.kind == PATTERN || node.kind.starts_with("tuple_pattern") {
            node.children.iter().for_each(|c| self.tuple(c, binding, written));
        } else {
            self.pattern(node, binding, written);
        }
    }

    fn pattern_part(&mut self, node: &SyntaxNode, binding: bool, written: bool) {
        if node.kind == PATTERN || node.kind.ends_with("_pattern") {
            self.pattern(node, binding, written);
        } else {
            self.visit(node);
        }
    }

    fn value_binding(&mut self, node: &SyntaxNode) {
        let outer = std::mem::replace(&mut self.declaring, binding_kind(node));
        node.children.iter().filter(|c| c.kind == PATTERN).for_each(|c| self.pattern(c, true, true));
        self.declaring = outer;
    }

    fn identifier_pattern(&mut self, node: &SyntaxNode, binding: bool, written: bool, tuple: bool) {
        let Some(name) = child(node, IDENTIFIER) else {
            return;
        };
        if binding {
            self.declare(name, self.declaring, written, tuple);
        } else {
            self.read(name);
        }
    }
}

/// Reads that a pattern shadows or repeats.
impl Walk {
    /// `let x = x + 1`: the initializer reads the outer `x`, so a read is placed just before the name.
    fn shadow_read(&mut self, node: &SyntaxNode, pattern: &SyntaxNode) {
        if let (Some(name), Some(initializer)) = (pattern_name(pattern), child(node, INITIALIZER))
            && reads(initializer, &text(name))
        {
            self.read_before(name);
        }
    }

    fn read_before(&mut self, name: &SyntaxNode) {
        let at = name.span;
        let offset = at.start_offset().saturating_sub(1);
        let before = Span::new(at.start_line(), at.start_column(), at.start_line(), at.start_column(), offset, offset).unwrap_or(at);
        self.read_here_and_around(&text(name), before);
    }

    /// `if let x`: the shorthand reads the outer `x` at the keyword.
    fn shorthand_read(&mut self, node: &SyntaxNode) {
        if let (Some(name), Some(keyword)) = (child(node, PATTERN).and_then(pattern_name), node.children.first()) {
            self.read_here_and_around(&text(name), keyword.span);
        }
    }

    fn read_here_and_around(&mut self, name: &str, span: Span) {
        self.builder.reference(name, span, ReferenceAccess::Read);
        let around = self.enclosing();
        self.builder.reference_in(around, name, span, ReferenceAccess::Read);
    }
}
