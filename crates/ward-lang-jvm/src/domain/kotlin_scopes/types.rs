//! Imports, types, members and functions of Kotlin.

use super::walk::{Walk, child, has, has_text, simple};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ImportOrigin, MODULE_ID, ScopeKind,
};
use ward_analysis_engine::domain::check::text as dotted;

impl Walk {
    pub(super) fn import_header(&mut self, node: &SyntaxNode) {
        if has_text(node, "*") {
            self.builder.mark_open(MODULE_ID);
            return;
        }
        let Some(path) = child(node, "identifier") else {
            return;
        };
        let Some(last) = path.children.iter().rfind(|c| c.kind == "simpleIdentifier") else {
            return;
        };
        let bound = child(node, "importAlias").and_then(simple).unwrap_or(last);
        let origin = ImportOrigin {
            specifier: dotted(path),
            member: dotted(last),
            site: node.span,
        };
        self.builder
            .declare_import(&dotted(bound), bound.span, origin, BTreeSet::new());
    }

    pub(super) fn class_like(&mut self, node: &SyntaxNode) {
        self.declare(simple(node), BindingKind::Class, false, &BTreeSet::new());
        let inherits = has(node, "delegationSpecifiers")
            || has(node, "enumClassBody")
            || has_text(node, "interface");
        self.scoped(node, ScopeKind::Class, inherits);
    }

    pub(super) fn companion(&mut self, node: &SyntaxNode) {
        let current = self.builder.current();
        self.builder.mark_open(current);
        self.declare(simple(node), BindingKind::Class, false, &BTreeSet::new());
        self.scoped(node, ScopeKind::Class, has(node, "delegationSpecifiers"));
    }

    pub(super) fn class_parameter(&mut self, node: &SyntaxNode) {
        let constant = has_text(node, "val");
        let kind = if constant {
            BindingKind::Constant
        } else if has_text(node, "var") {
            BindingKind::Variable
        } else {
            BindingKind::Parameter
        };
        self.declare(simple(node), kind, false, &BTreeSet::new());
        self.visit_kind(node, "expression");
    }

    pub(super) fn enum_entry(&mut self, node: &SyntaxNode) {
        let flags = BTreeSet::from([BindingFlag::Const]);
        self.declare(simple(node), BindingKind::Constant, false, &flags);
        node.children
            .iter()
            .filter(|c| c.kind != "simpleIdentifier")
            .for_each(|c| self.visit(c));
    }

    pub(super) fn type_alias(&mut self, node: &SyntaxNode) {
        let flags = BTreeSet::from([BindingFlag::TypeOnly]);
        self.declare(simple(node), BindingKind::Type, false, &flags);
    }

    pub(super) fn function(&mut self, node: &SyntaxNode) {
        if let Some(last) = child(node, "identifier").and_then(|i| i.children.last()) {
            self.builder.declare(
                &dotted(last),
                BindingKind::Function,
                last.span,
                BTreeSet::new(),
            );
        }
        let extension = has(node, "receiverType") || has_receiver(node);
        self.scoped(node, ScopeKind::Function, extension);
    }

    pub(super) fn value_parameter(&mut self, node: &SyntaxNode) {
        let name = child(node, "parameter").and_then(simple);
        self.declare(name, BindingKind::Parameter, false, &BTreeSet::new());
        self.visit_kind(node, "expression");
    }
}

/// A function written `fun Type.name` has a receiver, whose members are in scope.
fn has_receiver(node: &SyntaxNode) -> bool {
    node.children
        .windows(2)
        .any(|pair| pair[0].kind == "type" && dotted(&pair[1]) == ".")
}
