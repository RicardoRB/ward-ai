//! The checks of the parameters a function takes more of than it needs, and of the transmutes
//! between types that have no layout relative to each other (#1281). Each reads a note of the
//! compiler's facts and reports nothing where it is missing.
use super::shapes::every;
use super::{EXPRESSIONS, FactCheck};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;

fn noted(root: &SyntaxNode, types: &UnitTypeFacts, kind: &str, wanted: &str) -> Vec<Span> {
    every(root, kind).into_iter().filter(|node| types.at(&node.span).annotations.iter().any(|note| note == wanted)).map(|node| node.span).collect()
}

/// A parameter of `&mut` that the function only reads through.
#[must_use]
pub fn needless_pass_by_ref_mut(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["functionParam"], |root, types| noted(root, types, "functionParam", "needless-pass:ref-mut"))
}

/// A parameter taken by value that the function only reads through.
#[must_use]
pub fn needless_pass_by_value(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["functionParam"], |root, types| noted(root, types, "functionParam", "needless-pass:by-value"))
}

/// `transmute` between two types, one of which has no layout that the other's is defined by.
#[must_use]
pub fn transmute_undefined_repr(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| noted(root, types, "expression", "transmute:undefined-repr"))
}
