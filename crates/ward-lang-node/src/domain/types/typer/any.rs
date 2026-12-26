//! What can narrow a name of type `any`: `typeof`, `instanceof`, its constructor and a type
//! predicate. Any other test, such as one of its properties, leaves it `any`.

use super::Typer;
use super::narrowing::SEQUENCE;
use crate::domain::types::exprs;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::{parts, text, unquote};
use ward_analysis_api::domain::ir::SyntaxNode;

impl<'t> Typer<'t> {
    /// Whether the test that `name` sits in can narrow `any`: `typeof name`, `name instanceof C`,
    /// `name.constructor`, and a call that is given the name and may be a type predicate.
    pub(super) fn narrows_any(&self, name: &'t SyntaxNode) -> bool {
        let mut current = name;
        while let Some(parent) = self.model.parent(current) {
            if parent.kind == "arguments" {
                return self.model.parent(parent).is_none_or(|call| self.may_be_predicate(call));
            }
            let first = |part: &SyntaxNode| std::ptr::eq(part, current);
            match parts(parent).as_slice() {
                [_] => {}
                [open, _, _] if text(open) == "(" => {}
                _ if matches!(parent.kind.as_str(), "argument" | "argumentList" | SEQUENCE) => {}
                [operator, _] => return text(operator) == "typeof" && !self.compares_with_wide_kind(parent),
                [left, operator, right] if first(left) => {
                    return text(operator) == "instanceof" || (text(operator).ends_with('.') && text(right) == "constructor");
                }
                _ => return false,
            }
            current = parent;
        }
        false
    }

    /// Whether `typeof name` is compared with a kind that `any` stays `any` for.
    fn compares_with_wide_kind(&self, type_of: &SyntaxNode) -> bool {
        let compared = self.model.parent(type_of).map(parts).unwrap_or_default();
        matches!(compared.as_slice(), [_, _, _]) && compared.iter().any(|part| matches!(unquote(&text(part)).as_str(), "function" | "object"))
    }

    /// Whether `call` may return a type predicate: not when it declares another type, nor when what
    /// it calls is `any`.
    pub(super) fn may_be_predicate(&self, call: &'t SyntaxNode) -> bool {
        match self.call(call) {
            Some(known) => known.sig.guard.is_some() || !known.sig.returns.is_known(),
            None => parts(call).first().is_none_or(|callee| !self.is_any(callee)),
        }
    }

    /// Whether `expression` is `any`, as each member of an `any` is.
    fn is_any(&self, expression: &'t SyntaxNode) -> bool {
        let found = parts(expression);
        self.type_of(expression).name() == Some("any") || (exprs::member_name(&found).is_some() && self.is_any(found[0]))
    }
}

/// Whether the name is still `any`, which only a test of the name itself narrows.
pub(super) fn only_any(members: &[TsType]) -> bool {
    members.iter().all(|member| member.name() == Some("any"))
}
