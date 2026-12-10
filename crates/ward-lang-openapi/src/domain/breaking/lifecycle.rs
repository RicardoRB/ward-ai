//! Reads the lifecycle extensions of an operation: `deprecated`, `x-sunset`.
use super::CivilDate;
use crate::domain::document::DocNode;

/// The sunset extension.
pub const SUNSET: &str = "x-sunset";
/// The stability level extension.
pub const STABILITY: &str = "x-stability-level";

/// Whether the node says `deprecated: true`.
#[must_use]
pub fn deprecated(node: &DocNode) -> bool {
    node.get("deprecated").is_some_and(|value| value.text == "true")
}

/// The `x-sunset` node of the operation, if any.
#[must_use]
pub fn sunset(node: &DocNode) -> Option<&DocNode> {
    node.get(SUNSET)
}

/// The day of a sunset written as an RFC 3339 date or date-time; none when it is neither.
#[must_use]
pub fn day(sunset: &DocNode) -> Option<CivilDate> {
    CivilDate::parse(&sunset.text).or_else(|| CivilDate::parse_date_time(&sunset.text))
}

/// The day of the sunset of a deprecated node, if it has one.
#[must_use]
pub fn sunset_day(node: &DocNode) -> Option<CivilDate> {
    if deprecated(node) { sunset(node).and_then(day) } else { None }
}
