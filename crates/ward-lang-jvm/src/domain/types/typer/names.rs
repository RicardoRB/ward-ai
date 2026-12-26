//! Types a name, a field access and a qualified name.
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use super::{Typed, Typer};
use std::sync::Arc;
use crate::domain::types::jtype::JType;
use crate::domain::types::refs::field_ref;
use crate::domain::types::scope::binary_of;
use crate::domain::types::syntax::{child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer {
    pub(super) fn name(&mut self, identifier: &SyntaxNode) -> Typed {
        let name = text(identifier);
        if let Some(variable) = self.variable(&name) {
            return Typed::maybe(variable.clone());
        }
        if let Some(found) = self.field_of_enclosing(&name) {
            return found;
        }
        let exists = |candidate: &str| self.classes.exists(candidate);
        let imported = self
            .scope
            .static_owners(&exists, &name)
            .into_iter()
            .find_map(|owner| self.field_typed(&JType::class(&owner), &name));
        if let Some(found) = imported {
            return found;
        }
        match self.binary_name(&[&name]) {
            Some(binary) => Typed::naming(JType::class(&binary)),
            None => Typed { package: Some(name), ..Typed::default() },
        }
    }

    fn field_of_enclosing(&self, name: &str) -> Option<Typed> {
        self.scope.enclosing().iter().find_map(|owner| self.field_typed(&self.classes.self_type(owner), name))
    }

    pub(super) fn field_typed(&self, site: &JType, name: &str) -> Option<Typed> {
        let found = self.classes.field(site, name)?;
        let ty = found.member.ty.substitute(&found.bindings);
        let field = Arc::new(field_ref(&found.member));
        Some(Typed { field: Some(field), ..Typed::of(ty).with_constant(found.member.constant) })
    }

    /// Types `qualifier.name` and `qualifier.call(...)`.
    pub(super) fn member(&mut self, parts: &[SyntaxNode]) -> Typed {
        let qualifier = self.expression(&parts[0], None);
        let right = &parts[2];
        if parts.len() > MEMBER_ACCESS_PARTS {
            if let Some(last) = parts.last() {
                self.walk_children(last);
            }
            return Typed::default();
        }
        if right.kind == "methodCall" {
            return self.qualified_call(&qualifier, right);
        }
        if right.kind == "explicitGenericInvocation" {
            // shortcut: the explicit type arguments are not bound, inference types the call as
            // without them; bind them if a rule needs the declared instantiation.
            return child(right, "explicitGenericInvocationSuffix")
                .map_or_else(Typed::default, |suffix| self.qualified_call(&qualifier, suffix));
        }
        if right.kind != "identifier" {
            return Typed::default();
        }
        let name = text(right);
        if let Some(package) = &qualifier.package {
            let dotted = format!("{package}.{name}");
            let exists = |candidate: &str| self.classes.exists(candidate);
            return match binary_of(&exists, &dotted) {
                Some(binary) => Typed::naming(JType::class(&binary)),
                None => Typed { package: Some(dotted), ..Typed::default() },
            };
        }
        if let Some(owner) = &qualifier.named {
            return self.static_member(owner, &name);
        }
        qualifier.ty.map_or_else(Typed::default, |ty| self.value_member(&ty, &name))
    }

    fn static_member(&self, owner: &JType, name: &str) -> Typed {
        self.field_typed(owner, name).unwrap_or_else(|| {
            self.classes
                .member_class(owner.erased_name(), name)
                .map_or_else(Typed::default, |binary| Typed::naming(JType::class(&binary)))
        })
    }

    fn value_member(&self, ty: &JType, name: &str) -> Typed {
        if matches!(ty, JType::Array(_)) && name == "length" {
            return Typed::of(JType::primitive("int"));
        }
        self.site_of(ty).and_then(|site| self.field_typed(&site, name)).unwrap_or_default()
    }

    /// Records the variable a type pattern in `instanceof` declares.
    pub(super) fn instance_of(&mut self, pattern: &SyntaxNode) {
        let written = if pattern.kind == "typeType" { Some(pattern) } else { child(pattern, "typeType") };
        let Some(written) = written else { return };
        let identifiers: Vec<String> = crate::domain::types::syntax::find(written, "classType")
            .map(|found| children(found, "typeIdentifier").into_iter().map(text).collect())
            .unwrap_or_default();
        if let Some((binding, type_names)) = identifiers.split_last().filter(|(_, rest)| !rest.is_empty()) {
            let full: Vec<&str> = identifiers.iter().map(String::as_str).collect();
            if self.binary_name(&full).is_none() {
                let names: Vec<&str> = type_names.iter().map(String::as_str).collect();
                let ty = self.binary_name(&names).map(|binary| JType::class(&binary));
                self.declare_variable(binding.clone(), ty);
                return;
            }
        }
        self.declare_pattern(pattern);
    }

    /// Records the variable a type pattern or a case label declares.
    pub(super) fn declare_pattern(&mut self, node: &SyntaxNode) {
        let Some(written) = child(node, "typeType") else { return };
        let ty = self.written(written);
        let named: Vec<String> = child(node, "variableDeclarators")
            .map(|list| children(list, "variableDeclarator"))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|declarator| child(declarator, "variableDeclaratorId"))
            .filter_map(|id| child(id, "identifier"))
            .map(text)
            .collect();
        for name in named {
            self.declare_variable(name, ty.clone());
        }
        if let Some(name) = child(node, "identifier") {
            self.declare_variable(text(name), ty);
        }
    }
}
