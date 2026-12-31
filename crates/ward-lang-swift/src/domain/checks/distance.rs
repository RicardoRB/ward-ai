//! What `swift-variable-distance` knows of Swift: which values depend on when they are taken.
use super::trees::{child, compact, descendants};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Initializers that read a clock, so moving them changes what they measure. Each is the name a
/// project's own declaration would have to take, and the whole expression.
const CLOCK_READINGS: &[(&str, &str)] = &[
    ("Date", "Date()"),
    ("Date", "Date.now"),
    ("CFAbsoluteTimeGetCurrent", "CFAbsoluteTimeGetCurrent()"),
    ("CACurrentMediaTime", "CACurrentMediaTime()"),
    ("mach_absolute_time", "mach_absolute_time()"),
    ("DispatchTime", "DispatchTime.now()"),
    ("DispatchWallTime", "DispatchWallTime.now()"),
    ("ContinuousClock", "ContinuousClock.now"),
    ("ContinuousClock", "ContinuousClock().now"),
    ("SuspendingClock", "SuspendingClock.now"),
    ("SuspendingClock", "SuspendingClock().now"),
    ("ProcessInfo", "ProcessInfo.processInfo.systemUptime"),
];

/// Which of the variables whose names stand at `names` start from a clock reading.
#[must_use]
pub fn measures_time(root: &SyntaxNode, names: &[Span]) -> Vec<bool> {
    let readings: Vec<Option<&str>> = names.iter().map(|name| reading_of(root, name)).collect();
    if readings.iter().all(Option::is_none) {
        return vec![false; names.len()];
    }
    // read once for the file: a project's own declaration takes the name of a clock
    let declared = declared_names(root);
    readings.into_iter().map(|reading| reading.is_some_and(|name| !declared.contains(name))).collect()
}

/// The name of the clock that the variable at `name` starts from reading.
fn reading_of(root: &SyntaxNode, name: &Span) -> Option<&'static str> {
    let value = binding_of(root, name).and_then(|binding| child(binding, "initializer")).and_then(|i| child(i, "expression"))?;
    let written = compact(value);
    CLOCK_READINGS.iter().find(|(_, reading)| written == *reading).map(|(declared, _)| *declared)
}

/// The `pattern_initializer` that holds the name at `name`.
fn binding_of<'a>(node: &'a SyntaxNode, name: &Span) -> Option<&'a SyntaxNode> {
    // the children stand in order, so a long list is not walked for each variable
    let after = node.children.partition_point(|part| part.span.start_offset() <= name.start_offset());
    let holding = node.children[..after].last().filter(|part| name.start_offset() < part.span.end_offset())?;
    if holding.kind == "pattern_initializer" {
        return Some(holding);
    }
    binding_of(holding, name)
}

/// The names of the types and functions that the file declares.
fn declared_names(root: &SyntaxNode) -> HashSet<String> {
    ["class_name", "struct_name", "enum_name", "actor_name", "typealias_name", "function_name"]
        .iter()
        .flat_map(|kind| descendants(root, kind))
        .map(compact)
        .collect()
}
