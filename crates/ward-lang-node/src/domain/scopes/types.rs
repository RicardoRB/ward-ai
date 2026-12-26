//! Classes, interfaces, type aliases, enums, namespaces and exports, and the names inside types:
//! type references are reads, and type parameters, `infer` names, mapped keys and the parameters of
//! a function type are type-only declarations.

use super::functions::is_declared;
use super::names::{is_name, name_of};
use super::walk::Walk;
use crate::domain::syntax::{all_of, first_of, leaves, parts, text};
use std::collections::BTreeSet;
use std::ptr;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ScopeKind};

const SIGNATURES: [&str; 4] = [
    "callSignature",
    "constructSignature",
    "functionType",
    "constructorType",
];
const PARAMETER_KINDS: [&str; 3] = ["requiredParameter", "optionalParameter", "restParameter"];

fn is_same(part: &SyntaxNode, other: Option<&SyntaxNode>) -> bool {
    other.is_some_and(|other| ptr::eq(part, other))
}

fn type_only() -> BTreeSet<BindingFlag> {
    BTreeSet::from([BindingFlag::TypeOnly])
}

impl Walk {
    fn exported_flags(&self, mut flags: BTreeSet<BindingFlag>) -> BTreeSet<BindingFlag> {
        if self.exporting && self.exports_from(self.builder.current()) {
            flags.insert(BindingFlag::Exported);
        }
        flags
    }

    pub(super) fn class_declaration(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let name = first_of(&found, "identifier");
        let flags = self.exported_flags(BTreeSet::from([BindingFlag::Lexical]));
        if let Some(name) = name.filter(|_| node.kind == "classDeclaration") {
            self.builder
                .declare(&text(name), BindingKind::Class, name.span, flags);
        }
        self.builder.open(ScopeKind::Class, node.span);
        for part in found.into_iter().filter(|part| !is_same(part, name)) {
            self.visit(part);
        }
        self.builder.close();
    }

    pub(super) fn type_declaration(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let name = first_of(&found, "identifier");
        let own = if node.kind == "enumDeclaration" {
            BTreeSet::new()
        } else {
            type_only()
        };
        let flags = self.exported_flags(own);
        if let Some(name) = name {
            self.builder
                .declare(&text(name), BindingKind::Type, name.span, flags);
        }
        self.builder.open(ScopeKind::Block, node.span);
        self.type_parameters(&found);
        for part in found
            .into_iter()
            .filter(|part| !is_same(part, name) && part.kind != "typeParameters")
        {
            self.visit(part);
        }
        self.builder.close();
    }

    pub(super) fn namespace_declaration(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let name = first_of(&found, "namespaceName");
        // A dotted name `a.b` binds only its first part `a` in the enclosing scope.
        if let Some(leaf) = name.and_then(|dotted| parts(dotted).first().copied()).and_then(name_of) {
            self.builder
                .declare(&text(leaf), BindingKind::Type, leaf.span, BTreeSet::new());
        }
        let ambient = usize::from(is_declared(&found));
        self.ambient += ambient;
        self.builder.open(ScopeKind::Block, node.span);
        self.namespaces.push(self.builder.current());
        let outer = std::mem::replace(&mut self.exporting, false);
        for part in found.into_iter().filter(|part| !is_same(part, name)) {
            self.visit(part);
        }
        self.exporting = outer;
        self.namespaces.pop();
        self.builder.close();
        self.ambient -= ambient;
    }

    pub(super) fn export_statement(&mut self, node: &SyntaxNode) {
        let outer = self.exporting;
        self.exporting = true;
        self.generic(node);
        self.exporting = outer;
    }

    /// A re-export `export { a } from "m"` names no local binding.
    pub(super) fn export_from_block(&mut self, node: &SyntaxNode) {
        if first_of(&parts(node), "importFrom").is_none() {
            self.generic(node);
        }
    }

    pub(super) fn jsx_element_name(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let Some(first) = found.first() else {
            return;
        };
        let member = found.len() > 1 && matches!(text(found[1]).as_str(), "." | "?.");
        let component = text(first).chars().next().is_some_and(char::is_uppercase);
        if member || component {
            self.read(first);
        }
    }
}

/// Type expressions.
impl Walk {
    /// Visits the names of a type: references are reads, nested signatures and conditional or
    /// mapped types open scopes.
    pub(super) fn types(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "typeName" => self.type_name(node),
            "typeQuery" => self.type_query(node),
            "predefinedType" => self.predefined_type(node),
            "inferType" => self.declare_inferred(node),
            "conditionalType" => self.conditional(node),
            "mappedType" => self.mapped(node),
            "typeParameters" => {}
            kind if SIGNATURES.contains(&kind) => self.signature(node),
            _ => {
                for child in &node.children {
                    self.types(child);
                }
            }
        }
    }

    pub(super) fn type_name(&mut self, node: &SyntaxNode) {
        let first = parts(node).first().copied();
        // a dotted name `ns.Type` is a `namespaceName`: its first identifier is the one read
        let first = first.and_then(|part| if part.kind == "namespaceName" { parts(part).first().copied() } else { Some(part) });
        if let Some(name) = first.and_then(name_of) {
            self.builder.type_reference(&text(name), name.span);
        }
    }

    /// In `typeof import('m').x` the name is a member of the module, so nothing is read.
    pub(super) fn type_query(&mut self, node: &SyntaxNode) {
        if node.children.iter().any(|child| child.kind == "importType") {
            return;
        }
        let found = leaves(node);
        if let Some(name) = found
            .into_iter()
            .find(|leaf| is_name(leaf) && text(leaf) != "typeof")
        {
            self.read(name);
        }
        // `typeof f<typeof x>` reads `x` in its type arguments.
        for argument in node.children.iter().filter(|child| child.kind == "typeGeneric") {
            self.types(argument);
        }
    }

    pub(super) fn predefined_type(&mut self, node: &SyntaxNode) {
        let first = leaves(node).first().copied();
        if let Some(name) = first.filter(|leaf| is_name(leaf) && text(leaf) != "unique") {
            self.read(name);
        }
    }

    /// The check, the `extends` clause and the true branch see the names `infer` declares; the false
    /// branch, after the `:` of the condition, is outside them.
    fn conditional(&mut self, node: &SyntaxNode) {
        let outer = self.conditional_scope;
        self.conditional_scope = Some(self.builder.open(ScopeKind::Function, node.span));
        let colon = node.children.iter().position(|child| child.kind == "':'");
        let (inside, otherwise) = node.children.split_at(colon.map_or(node.children.len(), |at| at + 1));
        for child in inside {
            self.types(child);
        }
        self.conditional_scope = outer;
        self.builder.close();
        for child in otherwise {
            self.types(child);
        }
    }

    fn mapped(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Function, node.span);
        let key = parts(node)
            .into_iter()
            .find(|part| part.kind == "identifier")
            .and_then(name_of);
        if let Some(key) = key {
            self.declare_type_name(key);
        }
        for child in &node.children {
            self.types(child);
        }
        self.builder.close();
    }

    fn signature(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Function, node.span);
        let found = parts(node);
        self.type_parameters(&found);
        for list in all_of(&found, "parameterList") {
            self.declare_parameter_names(list);
        }
        for child in &node.children {
            self.types(child);
        }
        self.builder.close();
    }
}

/// Names that types declare.
impl Walk {
    fn declare_type_name(&mut self, name: &SyntaxNode) {
        self.builder
            .declare(&text(name), BindingKind::Type, name.span, type_only());
    }

    /// `infer X` declares `X` for the true branch of its condition, even when the clause sits
    /// inside a function type of the `extends` clause.
    fn declare_inferred(&mut self, node: &SyntaxNode) {
        let found = leaves(node);
        if let Some(name) = found
            .into_iter()
            .find(|leaf| is_name(leaf) && text(leaf) != "infer")
        {
            let scope = self.conditional_scope.unwrap_or_else(|| self.builder.current());
            self.builder
                .declare_in(scope, &text(name), BindingKind::Type, name.span, type_only());
        }
    }

    fn declare_parameter_names(&mut self, list: &SyntaxNode) {
        for parameter in &list.children {
            if PARAMETER_KINDS.contains(&parameter.kind.as_str()) {
                let first = leaves(parameter).first().copied();
                if let Some(name) = first.filter(|leaf| is_name(leaf)) {
                    self.declare_type_name(name);
                }
            } else {
                self.declare_parameter_names(parameter);
            }
        }
    }

    fn type_parameters(&mut self, found: &[&SyntaxNode]) {
        for list in all_of(found, "typeParameters") {
            self.declare_type_parameters(list);
        }
    }

    pub(super) fn declare_type_parameters(&mut self, node: &SyntaxNode) {
        if node.kind != "typeParameter" {
            for child in &node.children {
                self.declare_type_parameters(child);
            }
            return;
        }
        let found = parts(node);
        // `const T` and `in out T` put a modifier before the name
        let name = found.iter().find(|part| part.kind == "identifier").copied();
        if let Some(name) = name.and_then(name_of) {
            self.declare_type_name(name);
        }
        for part in found.iter().filter(|part| !is_same(part, name)) {
            self.types(part);
        }
    }
}
