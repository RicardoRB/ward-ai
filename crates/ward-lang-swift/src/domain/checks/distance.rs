//! What `swift-variable-distance` knows of Swift: which values depend on when they are taken.
use super::trees::{child, compact, descendants};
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

/// Whether the variable whose name stands at `name` starts from a clock reading.
#[must_use]
pub fn measures_time(root: &SyntaxNode, name: &Span) -> bool {
    let Some(value) = binding_of(root, name).and_then(|binding| child(binding, "initializer")).and_then(|i| child(i, "expression")) else {
        return false;
    };
    let written = compact(value);
    CLOCK_READINGS.iter().any(|(declared, reading)| written == *reading && !declares(root, declared))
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

/// Whether the file declares a type or a function of its own called `name`.
fn declares(root: &SyntaxNode, name: &str) -> bool {
    ["class_name", "struct_name", "enum_name", "actor_name", "typealias_name", "function_name"]
        .iter()
        .any(|kind| descendants(root, kind).into_iter().any(|declared| compact(declared) == name))
}
