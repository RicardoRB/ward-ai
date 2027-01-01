//! Where an optional chain may stop: `a?.b` is `undefined` when `a` is `null` or `undefined`, and
//! so is every member and call that follows in the chain.

use super::Typer;
use crate::domain::types::members::{boxed, is_nullish};
use crate::domain::types::model::{DeclKind, TsType};
use crate::domain::types::refs::sym_of_type;
use crate::domain::types::tree::{has_token, parts};
use crate::domain::types::exprs::{self, token};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether a chain stops before its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stops {
    Never,
    /// A `?.` stands on a value of which it cannot be told whether it is ever missing.
    Unsure,
    /// A `?.` stands on a value that may be `null` or `undefined`.
    May,
}

impl<'t> Typer<'t> {
    /// Whether the chain that the member access or the call `found` ends may stop before it.
    pub(super) fn stops(&self, found: &[&'t SyntaxNode]) -> Stops {
        let optional = match found {
            [_, arguments] if arguments.kind == "arguments" => has_token(arguments, "?."),
            _ if exprs::member_name(found).is_some() => exprs::is_optional(found),
            [_, operator, ..] => token(operator) == "?.",
            _ => return Stops::Never,
        };
        let receiver = found[0];
        let own = if optional { self.missing(&self.type_of(receiver)) } else { Stops::Never };
        let mut inner = parts(receiver);
        // `!` does not end a chain, parentheses do
        while let [asserted, bang] = inner.as_slice()
            && token(bang) == "!"
        {
            inner = parts(asserted);
        }
        let chained = inner.len() > 1 && token(inner[0]) != "(";
        if own == Stops::May || !chained { own } else { own.max(self.stops(&inner)) }
    }

    /// Whether a value of type `ty` may be `null` or `undefined`.
    fn missing(&self, ty: &TsType) -> Stops {
        let parts = self.expand(ty, 0);
        if parts.iter().any(|part| part.name() == Some("any")) {
            // what is read of `any` is `any`, with no `undefined` beside it
            Stops::Never
        } else if parts.iter().any(|part| is_nullish(part) || part.name() == Some("void")) {
            Stops::May
        } else if parts.iter().all(is_present) {
            Stops::Never
        } else {
            Stops::Unsure
        }
    }
}

/// Whether a value of type `ty` is never `null` or `undefined`, so far as its declaration says: not
/// for `any`, `unknown`, a type parameter and a name that is not read.
fn is_present(ty: &TsType) -> bool {
    match ty {
        TsType::Named(name, _, _) => {
            boxed(name).is_some() || name == "object" || sym_of_type(ty).is_some_and(|sym| {
                [DeclKind::Class, DeclKind::Interface, DeclKind::Enum].into_iter().any(|kind| !sym.of(kind).is_empty())
            })
        }
        TsType::Inter(intersected) => intersected.iter().any(is_present),
        TsType::Union(members) => members.iter().all(is_present),
        TsType::Unknown => false,
        TsType::Arr(_) | TsType::Tuple(_) | TsType::Fn(_) | TsType::Obj(_) | TsType::Typeof(..) => true,
    }
}
