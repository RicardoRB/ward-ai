//! The type of a name, as 0.12.x `NameTypes` reads it: from the binding the scope model resolves it
//! to, its declaration site, or the module and global declarations.

use super::Typer;
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::literals::{NUMBER, widen};
use crate::domain::types::members::value_of;
use crate::domain::types::model::TsType;
use crate::domain::types::program::NameRef;
use crate::domain::types::read::sigs::annotated;
use crate::domain::types::tree::{child, children, has_token, text};
use crate::domain::types::unit::{Site, SiteKind, id};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;

const TYPE_ANNOTATION: &str = "typeAnnotation";

impl<'t> Typer<'t> {
    /// Gives `parameter` the type its context expects, unless it already has one.
    pub(super) fn contextualize(&self, parameter: &SyntaxNode, ty: TsType) {
        self.contextual.borrow_mut().entry(id(parameter)).or_insert(ty);
    }

    pub(super) fn identifier(&self, node: &'t SyntaxNode) -> TsType {
        let name = text(node);
        if let Some(binding) = self.model.reference(&node.span).and_then(|reference| reference.resolved.as_ref()) {
            if binding.kind == BindingKind::Import {
                return self.module_value(&name);
            }
            return match self.model.site(&binding.declaration) {
                None => self.own_value(&name),
                Some(site) => match site.kind {
                    SiteKind::Variable => self.narrowed(node, binding, self.variable(site)),
                    SiteKind::Parameter => self.narrowed(node, binding, self.parameter(site.node)),
                    SiteKind::Function | SiteKind::Class => self.own_value(&name),
                },
            };
        }
        match name.as_str() {
            "true" | "false" | "null" | "undefined" => TsType::named(name),
            "NaN" | "Infinity" => TsType::named(NUMBER),
            "this" => self.this_type(node),
            _ => self.module_value(&name),
        }
    }

    /// The value of a name the unit binds: never the global of the same name, which it hides.
    fn own_value(&self, name: &str) -> TsType {
        if self.model.module.own(name).is_some() { self.module_value(name) } else { TsType::Unknown }
    }

    fn module_value(&self, name: &str) -> TsType {
        value_of(self.model.module.find(name).as_ref(), name)
    }

    /// The type of the variable that `site` declares.
    pub(crate) fn variable(&self, site: Site<'t>) -> TsType {
        if let Some(annotation) = child(site.node, TYPE_ANNOTATION) {
            return self.bind(&annotated(Some(annotation)));
        }
        let values = children(site.node, SINGLE);
        let Some(last) = values.last() else {
            return TsType::Unknown;
        };
        if !has_token(site.node, "=") {
            return TsType::Unknown;
        }
        let ty = self.type_of(last);
        if site.is_const { ty } else { widen(ty) }
    }

    /// The type of the parameter `node`.
    pub(crate) fn parameter(&self, node: &'t SyntaxNode) -> TsType {
        if let Some(annotation) = child(node, TYPE_ANNOTATION) {
            let ty = self.bind(&annotated(Some(annotation)));
            // an optional parameter may be left out, so it is also `undefined`
            return if (node.kind == "optionalParameter" || has_token(node, "?")) && ty.is_known() { TsType::Union(vec![ty, TsType::named("undefined")]) } else { ty };
        }
        let values = children(node, SINGLE);
        if let (true, Some(last)) = (has_token(node, "="), values.last()) {
            return widen(self.type_of(last));
        }
        self.contextual.borrow().get(&id(node)).cloned().unwrap_or(TsType::Unknown)
    }

    /// The type of `this` at `node`: the instance of the enclosing class.
    pub(super) fn this_type(&self, node: &SyntaxNode) -> TsType {
        let mut current = node;
        loop {
            let Some(parent) = self.model.parent(current) else {
                return TsType::Unknown;
            };
            match parent.kind.as_str() {
                "functionDeclaration" => return TsType::Unknown,
                "classDeclaration" => return self.instance_of(parent),
                _ => current = parent,
            }
        }
    }

    fn instance_of(&self, declaration: &SyntaxNode) -> TsType {
        let Some(name) = child(declaration, "identifier").map(text) else {
            return TsType::Unknown;
        };
        match self.model.module.find(&name) {
            None => TsType::Unknown,
            Some(sym) => TsType::Named(name.clone(), Vec::new(), Some(Arc::new(NameRef::resolved(Some(sym), name)))),
        }
    }
}
