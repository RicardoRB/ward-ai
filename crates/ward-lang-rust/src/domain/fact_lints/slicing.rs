//! The checks of the lints that compare the type of a borrow with the type of what it borrows (#1283).
use super::shapes::every;
use super::{EXPRESSIONS, FactCheck};
use ward_analysis_engine::domain::check::RuleCheck;

/// `&x[..]` where `x` is a shared reference to a slice or a string already: the full range gives the type back, so the
/// slicing says nothing. A reference of another kind (`&mut`, a reference to a reference, an owned value) changes the
/// type or the borrow and is left to the lints of dereferencing.
#[must_use]
pub fn redundant_slicing(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter_map(|node| {
                let [amp, indexed] = node.children.as_slice() else { return None };
                let [target, open, range, _] = indexed.children.as_slice() else { return None };
                let full = range.children.len() == 1 && range.children[0].kind == "'..'";
                if amp.kind != "'&'" || open.kind != "'['" || !full {
                    return None;
                }
                let (outer, inner) = (types.type_of(&node.span)?, types.type_of(&target.span)?);
                let slice = inner.name == "&" && inner.arguments.first().is_some_and(|held| matches!(held.name.as_str(), "[]" | "str"));
                (slice && outer == inner).then_some(node.span)
            })
            .collect()
    })
}
