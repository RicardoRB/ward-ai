//! Records the variables declarations introduce and types their initializers.
use super::Typer;
use crate::domain::types::jtype::JType;
use crate::domain::types::syntax::{child, children, dimensions, text};
use crate::domain::types::written::Written;
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer {
    pub(super) fn declarator(&mut self, node: &SyntaxNode) {
        let declared = child(node, "variableDeclaratorId")
            .and_then(|id| child(id, "identifier"))
            .and_then(|name| self.variable(&text(name)).cloned().flatten());
        for initializer in children(node, "variableInitializer") {
            match child(initializer, "expression") {
                Some(value) => {
                    self.expression(value, declared.as_ref());
                }
                None => initializer.children.iter().for_each(|part| self.walk_other(part)),
            }
        }
    }

    fn walk_other(&mut self, node: &SyntaxNode) {
        if node.kind == "expression" {
            self.expression(node, None);
        } else {
            node.children.iter().for_each(|part| self.walk_other(part));
        }
    }

    pub(super) fn local(&mut self, node: &SyntaxNode) {
        if let Some(inferred) = child(node, "expression") {
            let value = self.expression(inferred, None);
            if let Some(name) = child(node, "identifier") {
                self.declare_variable(text(name), value.ty.filter(|ty| !ty.is_null()));
            }
            return;
        }
        let base = child(node, "typeType").and_then(|written| self.written(written));
        let declarators = children(node, "variableDeclarators").into_iter().flat_map(|list| children(list, "variableDeclarator"));
        for declarator in declarators {
            let id = child(declarator, "variableDeclaratorId").unwrap_or(declarator);
            if let Some(name) = child(id, "identifier") {
                let ty = base.clone().map(|found| JType::array_of(found, dimensions(id)));
                self.declare_variable(text(name), ty);
            }
            self.declarator(declarator);
        }
    }

    pub(super) fn for_each(&mut self, node: &SyntaxNode) {
        let iterable = child(node, "expression").map(|found| self.expression(found, None)).unwrap_or_default();
        let written = child(node, "typeType").and_then(|found| self.written(found));
        let element = written.or_else(|| iterable.ty.as_ref().and_then(|ty| self.element_of(ty)));
        if let Some(name) = child(node, "variableDeclaratorId").and_then(|id| child(id, "identifier")) {
            self.declare_variable(text(name), element);
        }
    }

    fn element_of(&self, iterable: &JType) -> Option<JType> {
        match iterable {
            JType::Array(component) => Some(component.as_ref().clone()),
            JType::Class { .. } => match self.classes.as_super(iterable, "java.lang.Iterable")? {
                JType::Class { args, .. } if args.len() == 1 => match &args[0] {
                    JType::Wildcard { bound, .. } => bound.as_deref().cloned(),
                    other => Some(other.clone()),
                },
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn catch_clause(&mut self, node: &SyntaxNode) {
        let alternatives: Vec<Option<JType>> = child(node, "catchType")
            .map(|types| children(types, "qualifiedName"))
            .unwrap_or_default()
            .into_iter()
            .map(|name| {
                let written = text(name);
                self.binary_name(&written.split('.').collect::<Vec<_>>()).map(|binary| JType::class(&binary))
            })
            .collect();
        let mut caught = alternatives.first().cloned().flatten();
        for next in alternatives.iter().skip(1) {
            caught = self.unify(caught.as_ref(), next.as_ref());
        }
        self.frames_push();
        if let Some(name) = child(node, "identifier") {
            self.declare_variable(text(name), caught);
        }
        if let Some(block) = child(node, "block") {
            self.walk(block);
        }
        self.frames_pop();
    }

    pub(super) fn resource(&mut self, node: &SyntaxNode) {
        let initial = child(node, "expression").map(|found| self.expression(found, None)).unwrap_or_default();
        let written = child(node, "classOrInterfaceType").and_then(|ty| child(ty, "classType")).and_then(|ty| {
            let exists = |candidate: &str| self.classes.exists(candidate);
            Written { scope: &self.scope, exists: &exists }.class_type(ty)
        });
        let name = child(node, "variableDeclaratorId").and_then(|id| child(id, "identifier")).or_else(|| child(node, "identifier"));
        if let Some(found) = name {
            self.declare_variable(text(found), written.or(initial.ty));
        }
    }
}
