//! The type of a name, as 0.12.x `NameTypes` reads it: from the binding the scope model resolves it
//! to, its declaration site, or the module and global declarations.

use super::{FUNCTION_KINDS, Typer};
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::literals::{NUMBER, widen};
use crate::domain::types::members::value_of;
use crate::domain::types::model::TsType;
use crate::domain::types::program::NameRef;
use crate::domain::types::read::sigs::annotated;
use crate::domain::types::tree::{child, children, has_token, parts, text};
use crate::domain::types::unit::{Site, SiteKind, id};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, BindingKind};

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
                None => self.module_value(&name),
                Some(site) => match site.kind {
                    SiteKind::Variable => self.unless_narrowed(node, binding, self.variable(site)),
                    SiteKind::Parameter => self.unless_narrowed(node, binding, self.parameter(site.node)),
                    SiteKind::Function | SiteKind::Class => self.module_value(&name),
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

    /// The declared type of a name, or unknown when an earlier test of the name may have narrowed it:
    /// the facts follow no flow, so a union (or `unknown`) that a guard narrows is not judged.
    fn unless_narrowed(&self, node: &'t SyntaxNode, binding: &Binding, declared: TsType) -> TsType {
        let narrowable = matches!(&declared, TsType::Union(_)) || matches!(&declared, TsType::Named(name, _, _) if name == "unknown");
        let tested = narrowable
            && self.model.references_to(binding).any(|earlier| {
                earlier.span.start_offset() < node.span.start_offset()
                    && self.model.nodes_at(&earlier.span).into_iter().any(|found| self.is_tested(found))
            });
        if tested { TsType::Unknown } else { declared }
    }

    /// Whether the name sits in a test: a condition, an operand of `&&`, `||`, `??` or a comparison,
    /// or the operand of `!` or `typeof`, within its own function.
    fn is_tested(&self, name: &'t SyntaxNode) -> bool {
        let mut current = name;
        while let Some(parent) = self.model.parent(current) {
            if FUNCTION_KINDS.contains(&parent.kind.as_str()) {
                return false;
            }
            if tests(parent, current) {
                return true;
            }
            current = parent;
        }
        false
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

const TESTING_OPERATORS: [&str; 8] = ["&&", "||", "??", "===", "!==", "==", "!=", "instanceof"];

/// Whether `parent` tests `child`: the condition of an `if`, a loop or `?:`, an operand of a
/// logical operator or comparison, or the operand of `!` or `typeof`.
fn tests(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    let same = |other: &SyntaxNode| std::ptr::eq(other, child);
    match parent.kind.as_str() {
        "ifStatement" | "iterationStatement" => child.kind == "expressionSequence",
        SINGLE => match parts(parent).as_slice() {
            [test, question, _, colon, _] if text(question) == "?" && text(colon) == ":" => same(test),
            [left, operator, right] if TESTING_OPERATORS.contains(&text(operator).as_str()) => same(left) || same(right),
            [operator, operand] if matches!(text(operator).as_str(), "!" | "typeof") => same(operand),
            _ => false,
        },
        _ => false,
    }
}
