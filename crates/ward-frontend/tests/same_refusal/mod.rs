//! Helpers the Java and Python format tests share: goldens compared as the Java formatter wrote them.

use ward_analysis_api::domain::format::FormatResult;

/// The golden of a source is its text when the formatter changed nothing.
pub fn expected(result: FormatResult, source: &str) -> FormatResult {
    match result {
        FormatResult::Formatted(text) if text == source => FormatResult::Unchanged,
        other => other,
    }
}

/// Whether a refusal says what the Java one says; the line counts unless the source is listed in
/// `line_differs`.
pub fn same_refusal(
    line_differs: &[&str],
    name: &str,
    ours: &FormatResult,
    theirs: &FormatResult,
) -> bool {
    match (ours, theirs) {
        (
            FormatResult::Refused { reason: ours, .. },
            FormatResult::Refused { reason: theirs, .. },
        ) if line_differs.contains(&name) => ours == theirs,
        _ => ours == theirs,
    }
}
