//! The checks of a `!!` or `?.` that a name with known nullness gets.
use super::{ATOMIC, OPERATION, POSTFIX, nodes};
use crate::domain::checks::support::{TypedCheck, TypedFind};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, Nullness, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::rule::FactNeed;

/// The operations a name can get that the nullness rules judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// The not-null assertion `!!`.
    NotNull,
    /// The safe call `?.`.
    SafeCall,
}

impl Operation {
    /// Whether the operation's text is this operation.
    fn matches(self, text: &str) -> bool {
        match self {
            Self::NotNull => text == "!!",
            Self::SafeCall => text.starts_with("?."),
        }
    }
}

/// Reports a Kotlin `name!!` or `name?.member` whose name has the `wanted` nullness. A name whose
/// nullness is unknown, such as one smart-cast by an earlier check, is never reported.
#[must_use]
pub fn nullable_operation(operation: Operation, wanted: Nullness, message: String) -> TypedCheck {
    let need = FactNeed::of(&[ATOMIC], &[FactKind::Annotations]);
    let find: TypedFind = Box::new(move |root, types| {
        nodes(root, POSTFIX)
            .into_iter()
            .filter(|post| nullness_of(post, types, operation) == Some(wanted))
            .map(|post| post.span)
            .collect()
    });
    TypedCheck::new(message, need, find)
}

/// The nullness of the name that `postfix` applies one `operation` to; none for any other shape,
/// so a longer chain is not read.
fn nullness_of(
    postfix: &SyntaxNode,
    types: &UnitTypeFacts,
    operation: Operation,
) -> Option<Nullness> {
    match postfix.children.as_slice() {
        [name, applied]
            if name.kind == ATOMIC
                && applied.kind == OPERATION
                && operation.matches(&text(applied)) =>
        {
            Some(types.nullness(&name.span))
        }
        _ => None,
    }
}
