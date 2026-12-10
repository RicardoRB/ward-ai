//! The type of a response header, which oasdiff judges by type and format together: it breaks a
//! client when the base type was not text and the new one is not a narrower or equal form, or when
//! a format was widened or replaced.
use super::{SchemaChange, SchemaSides};
use crate::domain::document::DocNode;

const TYPE: &str = "type";
const FORMAT: &str = "format";
const NARROWING_FORMATS: [&str; 2] = ["int64", "int32"];

/// The header type change of one schema pair, as the kind `header-type-changed`.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    if sides.request() || !changed(base, revision) {
        return Vec::new();
    }
    vec![SchemaChange::new(
        "header-type-changed",
        revision.get(TYPE).unwrap_or(revision),
    )]
}

fn changed(base: &DocNode, revision: &DocNode) -> bool {
    let (Some(before), Some(after)) = (base.string(TYPE), revision.string(TYPE)) else {
        return false;
    };
    if before == after {
        format_changed(base.string(FORMAT), revision.string(FORMAT))
    } else {
        type_replaced(before, after)
    }
}

/// A format that was widened or swapped; adding a format or narrowing int64 to int32 is fine.
fn format_changed(before: Option<&str>, after: Option<&str>) -> bool {
    let Some(before) = before else {
        return false;
    };
    if Some(before) == after {
        return false;
    }
    let rank = |format: &str| NARROWING_FORMATS.iter().position(|known| *known == format);
    let narrowed = after.is_some_and(|after| {
        rank(before).is_some() && rank(after).is_some_and(|later| Some(later) > rank(before))
    });
    !narrowed
}

/// A type replaced by one that is neither text-compatible, narrower nor the generalized one.
fn type_replaced(before: &str, after: &str) -> bool {
    let narrowed = before == "number" && after == "integer";
    let generalized = before == "integer" && after == "number";
    before != "string" && !narrowed && !generalized
}
