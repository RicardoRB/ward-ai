//! The type of a function and what it returns, as 0.12.x `FunctionTypes` infers it: a declared
//! return type, or the types of its `return` statements.

use super::Typer;
use super::completion::End;
use crate::domain::types::exprs::SINGLE;
use crate::domain::types::literals::{inferred_result, widen};
use crate::domain::types::model::{Guard, Param, Sig, TsType};
use crate::domain::types::read::sigs;
use crate::domain::types::tree::{child, has_token, parts};
use crate::domain::types::unit::id;
use ward_analysis_api::domain::ir::SyntaxNode;

const FUNCTION_KINDS: [&str; 4] = ["functionDeclaration", "anonymousFunction", "arrowFunctionDeclaration", "propertyMemberDeclaration"];

fn signature_holder(function: &SyntaxNode) -> &SyntaxNode {
    child(function, "callSignature").unwrap_or(function)
}

impl<'t> Typer<'t> {
    pub(super) fn function_type(&self, node: &'t SyntaxNode) -> TsType {
        let mut function = node;
        if node.kind == "anonymousFunction" {
            let found = parts(node);
            if found.len() == 1 {
                function = found[0];
            }
        }
        let declared = sigs::of(signature_holder(function));
        let returns = if declared.returns.is_known() { self.bind(&declared.returns) } else { self.return_of(Some(function)) };
        let params = declared.params.iter().map(|param| Param { name: param.name.clone(), ty: self.bind(&param.ty), optional: param.optional, rest: param.rest }).collect();
        let guard = declared.guard.map(|guard| Box::new(Guard { ty: self.bind(&guard.ty), ..*guard }));
        TsType::Fn(Box::new(Sig { type_params: declared.type_params, params, returns, guard }))
    }

    /// What `function` returns: its declared type, or the type its body returns.
    pub fn return_of(&self, function: Option<&'t SyntaxNode>) -> TsType {
        let Some(function) = function.filter(|function| FUNCTION_KINDS.contains(&function.kind.as_str())) else {
            return TsType::Unknown;
        };
        let declared = sigs::returns(signature_holder(function));
        if declared.is_known() {
            return self.bind(&declared);
        }
        if !self.inferring.borrow_mut().insert(id(function)) {
            return TsType::Unknown;
        }
        let inferred = self.infer(function);
        self.inferring.borrow_mut().remove(&id(function));
        if has_token(function, "async") && inferred.is_known() { TsType::named_with("Promise", vec![inferred]) } else { inferred }
    }

    fn infer(&self, function: &'t SyntaxNode) -> TsType {
        // A generator returns a generator object, never the type its `return` statements give.
        if has_token(function, "*") {
            return TsType::Unknown;
        }
        if let Some(body) = child(function, "arrowFunctionBody") {
            return match child(body, SINGLE) {
                Some(expression) => inferred_result(&[self.type_of(expression)]),
                None => self.block_return(function, child(body, "functionBody")),
            };
        }
        self.block_return(function, child(function, "functionBody"))
    }

    fn block_return(&self, function: &'t SyntaxNode, body: Option<&'t SyntaxNode>) -> TsType {
        let Some(body) = body else {
            return TsType::Unknown;
        };
        let mut types = Vec::new();
        self.returns(body, &mut types);
        if types.is_empty() {
            return self.without_return(function, body);
        }
        if types.iter().any(|ty| !ty.is_known()) {
            return TsType::Unknown;
        }
        // where the end of the body is reached the result has `undefined` too, which is not added
        // here, so such a result is widened and names no closed set of values
        let kept = inferred_result(&types);
        let widened = inferred_result(&types.into_iter().map(widen).collect::<Vec<_>>());
        if kept == widened || self.body_end(body) != End::NotReached { widened } else { kept }
    }

    /// What a function with no `return` gives: `never` for a function expression whose end is
    /// not reached, and `void` for every declaration and method.
    fn without_return(&self, function: &SyntaxNode, body: &'t SyntaxNode) -> TsType {
        let expression = matches!(function.kind.as_str(), "arrowFunctionDeclaration" | "anonymousFunction");
        match expression.then(|| self.body_end(body)) {
            Some(End::NotReached) => TsType::named("never"),
            Some(End::Unsure) => TsType::Unknown,
            Some(End::Reached) | None => TsType::named("void"),
        }
    }

    fn returns(&self, node: &'t SyntaxNode, types: &mut Vec<TsType>) {
        for part in parts(node) {
            if FUNCTION_KINDS.contains(&part.kind.as_str()) || part.kind == "classDeclaration" {
                continue;
            }
            if part.kind == "returnStatement" {
                types.push(child(part, "expressionSequence").map_or(TsType::Unknown, |value| self.type_of(value)));
            } else {
                self.returns(part, types);
            }
        }
    }
}
