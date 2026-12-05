//! Declares the names a Python statement binds: assignment targets, definitions, parameters and
//! `global` or `nonlocal` aliases. An assignment declares a name once per scope; a definition
//! declares it each time, so a redefinition is visible to rules.

use super::walk::Walk;
use crate::domain::syntax::{children, elements, identifier, is_bracketed, is_list, unwrap};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, MODULE_ID, ReferenceAccess, ScopeKind,
};

const ANNOTATION: usize = 2;
const NAMED_EXPRESSION_SCOPES: [ScopeKind; 4] = [
    ScopeKind::Module,
    ScopeKind::Function,
    ScopeKind::Lambda,
    ScopeKind::Class,
];

impl Walk {
    /// Declares the targets of an assignment, a loop header or a `with` item.
    pub(super) fn target(&mut self, node: &SyntaxNode, destructured: bool) {
        self.target_of(node, destructured, !destructured);
    }

    /// `unpacking` is false below a loop header, whose names are not unpacked names.
    fn target_of(&mut self, node: &SyntaxNode, destructured: bool, unpacking: bool) {
        let inner = unwrap(node);
        if inner.kind == "name" {
            self.assign_flagged(inner, destructured, destructured && unpacking);
        } else if is_list(inner) {
            for element in elements(inner) {
                self.target_of(element, true, unpacking);
            }
        } else if inner.kind == "star_expr" {
            self.target_of(&inner.children[1], true, unpacking);
        } else if is_bracketed(inner) {
            self.target_of(&inner.children[1], destructured, unpacking);
        } else {
            self.visit(inner);
        }
    }

    /// Assigns `name`: declares it in this scope unless a binding or alias covers it.
    pub(super) fn assign(&mut self, name: &SyntaxNode, destructured: bool) {
        self.assign_flagged(name, destructured, false);
    }

    fn assign_flagged(&mut self, name: &SyntaxNode, destructured: bool, unpacked: bool) {
        let word = identifier(name);
        let here = self.builder.declared(self.builder.current(), &word);
        let aliased_global = here.is_some_and(|binding| binding.has(BindingFlag::Global));
        let absent = here.is_none();
        if aliased_global {
            if !self.builder.declares(MODULE_ID, &word) {
                self.builder.declare_in(
                    MODULE_ID,
                    &word,
                    BindingKind::Variable,
                    name.span,
                    BTreeSet::new(),
                );
            }
        } else if absent {
            let mut flags = self.flags_in(self.builder.current(), &word);
            if destructured {
                flags.insert(BindingFlag::Destructured);
            }
            if unpacked {
                flags.insert(BindingFlag::Unpacked);
            }
            self.builder
                .declare(&word, BindingKind::Variable, name.span, flags);
        }
        self.builder
            .reference(&word, name.span, ReferenceAccess::Write);
    }

    /// Binds the target of an assignment expression. PEP 572 binds it in the nearest scope that is
    /// not a comprehension, so inside a comprehension the name lands in the enclosing scope.
    pub(super) fn walrus(&mut self, name: &SyntaxNode) {
        let scope = self.builder.nearest(&NAMED_EXPRESSION_SCOPES);
        if scope == self.builder.current() {
            self.assign(name, false);
            return;
        }
        let word = identifier(name);
        if !self.builder.declares(scope, &word) {
            let flags = self.flags_in(scope, &word);
            self.builder
                .declare_in(scope, &word, BindingKind::Variable, name.span, flags);
        }
        self.builder
            .reference_in(scope, &word, name.span, ReferenceAccess::Write);
    }

    /// Declares a function, class or parameter name in the current scope.
    pub(super) fn define(&mut self, name: &SyntaxNode, kind: BindingKind) {
        let word = identifier(name);
        let flags = self.flags_in(self.builder.current(), &word);
        self.builder.declare(&word, kind, name.span, flags);
    }

    /// Declares a function or class name in `scope`, which may not be the current one.
    pub(super) fn define_in(&mut self, scope: usize, name: &SyntaxNode, kind: BindingKind) {
        if scope == self.builder.current() {
            self.define(name, kind);
        } else {
            let word = identifier(name);
            let flags = self.flags_in(scope, &word);
            self.builder
                .declare_in(scope, &word, kind, name.span, flags);
        }
    }

    pub(super) fn flags_in(&self, scope: usize, name: &str) -> BTreeSet<BindingFlag> {
        let mut flags = BTreeSet::new();
        if scope == MODULE_ID && self.exported.contains(name) {
            flags.insert(BindingFlag::Exported);
        }
        flags
    }

    /// Collects the parameter names of a parameter list, visiting defaults and annotations.
    pub(super) fn parameters<'t>(&mut self, list: Option<&'t SyntaxNode>) -> Vec<&'t SyntaxNode> {
        let mut names = Vec::new();
        for child in list.map_or(&[][..], |node| node.children.as_slice()) {
            if child.kind == "tfpdef" || child.kind == "vfpdef" {
                names.push(&child.children[0]);
                for part in child.children.iter().skip(ANNOTATION) {
                    self.visit(part);
                }
            } else if child.kind == "test" {
                self.visit(child);
            }
        }
        names
    }

    /// Records `global x` or `nonlocal x` as an alias binding in a function.
    pub(super) fn alias(&mut self, statement: &SyntaxNode, flag: BindingFlag) {
        if self.builder.kind_of(self.builder.current()) == ScopeKind::Module {
            return;
        }
        for name in children(statement, "name") {
            self.builder.declare(
                &identifier(name),
                BindingKind::Variable,
                name.span,
                BTreeSet::from([flag]),
            );
        }
    }
}
