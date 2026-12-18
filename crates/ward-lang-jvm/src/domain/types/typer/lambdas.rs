//! Types lambdas: their parameters from the functional interface they meet, and their results.
use super::calls::Prepared;
use super::{Typed, Typer};
use crate::domain::types::hierarchy::Found;
use crate::domain::types::infer::Shape;
use crate::domain::types::jtype::{Bindings, JType};
use crate::domain::types::model::JvmMethod;
use crate::domain::types::syntax::{child, children, find, text, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer {
    /// The lambda an `expression` consists of, when it is one.
    pub(super) fn lambda_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
        match expression.children.as_slice() {
            [only] if only.kind == "lambdaExpression" => Some(only),
            _ => None,
        }
    }

    pub(super) fn is_reference(expression: &SyntaxNode) -> bool {
        expression.children.iter().any(|part| token(part) == "::")
    }

    pub(super) fn lambda_parameters(&self, lambda: &SyntaxNode) -> Vec<SyntaxNode> {
        let Some(parameters) = child(lambda, "lambdaParameters") else { return Vec::new() };
        let mut found: Vec<SyntaxNode> = children(parameters, "identifier").into_iter().cloned().collect();
        for list in children(parameters, "formalParameterList") {
            found.extend(children(list, "formalParameter").into_iter().cloned());
        }
        for list in children(parameters, "lambdaLVTIList") {
            found.extend(children(list, "lambdaLVTIParameter").into_iter().cloned());
        }
        found
    }

    pub(super) fn deferred_all(&mut self, prepared: &Prepared<'_>, chosen: Option<&Found<JvmMethod>>, bound: &mut Bindings, variables: &HashSet<String>) {
        let params: Vec<JType> = chosen
            .map(|found| found.member.params.iter().map(|p| p.substitute(&found.bindings)).collect())
            .unwrap_or_default();
        for (index, node) in prepared.nodes.iter().enumerate() {
            if prepared.arguments[index].deferred() {
                let declared = params.get(index).map(|param| param.substitute(bound));
                self.deferred(node, declared, variables, bound);
            }
        }
    }

    fn deferred(&mut self, node: &SyntaxNode, declared: Option<JType>, variables: &HashSet<String>, bound: &mut Bindings) {
        let Some(lambda) = Self::lambda_of(node) else {
            self.expression(node, declared.as_ref());
            return;
        };
        let shape = declared.as_ref().and_then(|ty| self.classes.shape(ty));
        let params = self.parameter_types(lambda, shape.as_ref(), variables);
        let body = self.lambda_body(lambda, &params);
        if let (Some(found), Some(result)) = (&shape, &body) {
            self.classes.unify(&found.returns, result, variables, bound);
        }
        let typed = Typed { result: body, ..Typed::maybe(declared) };
        self.record(node, &typed);
        self.record(lambda, &typed);
    }

    fn parameter_types(&self, lambda: &SyntaxNode, shape: Option<&Shape>, variables: &HashSet<String>) -> Vec<Option<JType>> {
        (0..self.lambda_parameters(lambda).len())
            .map(|at| shape.and_then(|found| found.params.get(at)).and_then(|ty| Self::cleanup(ty, variables)))
            .collect()
    }

    /// The type with the unresolved type variables of `variables` dropped.
    pub(super) fn cleanup(ty: &JType, variables: &HashSet<String>) -> Option<JType> {
        match ty {
            JType::Var(name) if variables.contains(name) => None,
            JType::Class { name, args } => {
                let cleaned: Option<Vec<JType>> = args.iter().map(|arg| Self::cleanup(arg, variables)).collect();
                Some(JType::Class { name: name.clone(), args: cleaned.unwrap_or_default() })
            }
            JType::Array(component) => Self::cleanup(component, variables).map(|found| JType::Array(Box::new(found))),
            JType::Wildcard { bound: Some(bound), upper } => {
                Self::cleanup(bound, variables).map(|found| JType::Wildcard { bound: Some(Box::new(found)), upper: *upper })
            }
            other => Some(other.clone()),
        }
    }

    pub(super) fn lambda(&mut self, node: &SyntaxNode, target: Option<&JType>) -> Typed {
        let shape = target.and_then(|ty| self.classes.shape(ty));
        let params = self.parameter_types(node, shape.as_ref(), &HashSet::new());
        let result = self.lambda_body(node, &params);
        let typed = Typed { result, ..Typed::maybe(target.cloned()) };
        self.record(node, &typed);
        typed
    }

    fn lambda_body(&mut self, lambda: &SyntaxNode, params: &[Option<JType>]) -> Option<JType> {
        self.frames_push();
        for (index, parameter) in self.lambda_parameters(lambda).iter().enumerate() {
            let name = if parameter.kind == "identifier" { text(parameter) } else { find(parameter, "identifier").map(text).unwrap_or_default() };
            let explicit = child(parameter, "typeType").and_then(|written| self.written(written));
            self.declare_variable(name, explicit.or_else(|| params.get(index).cloned().flatten()));
        }
        let result = child(lambda, "lambdaBody").and_then(|body| self.body_type(body));
        self.frames_pop();
        result
    }

    fn body_type(&mut self, body: &SyntaxNode) -> Option<JType> {
        if let Some(expression) = child(body, "expression") {
            return self.expression(expression, None).ty;
        }
        let returns = self.collecting_returns(body);
        let mut merged = returns.first().cloned().flatten();
        for next in returns.iter().skip(1) {
            merged = self.unify(merged.as_ref(), next.as_ref());
        }
        merged
    }
}

impl Typer {
    /// The type `Qualifier::name` returns: the return type every method of that name of the
    /// qualifier shares, none when they differ, are generic, or the qualifier is unknown.
    pub(super) fn reference_result(&self, qualifier: &Typed, name: &str) -> Option<JType> {
        let site = qualifier.named.clone().or_else(|| qualifier.ty.as_ref().and_then(|ty| self.site_of(ty)))?;
        let methods = self.classes.methods(&site, name);
        let first = methods.first()?.member.returns.clone();
        let same = methods.iter().all(|found| found.member.returns == first && found.member.type_params.is_empty());
        (same && !matches!(first, JType::Var(_))).then_some(first)
    }
}
