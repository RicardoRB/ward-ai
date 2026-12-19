//! Strings joined over a backslash line continuation.
use super::helpers::of_kinds;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Strings joined without an operator over a backslash line continuation.
#[must_use]
pub fn multi_line_implicit_string_concatenation(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom"])
        .into_iter()
        .filter(|visit| {
            visit.node.children.windows(2).any(|pair| {
                let strings = pair.iter().all(|c| c.kind == "STRING");
                // Spans count code points; the text is sliced in bytes.
                let (first, second) = (pair[0].span.byte_range(unit.text()), pair[1].span.byte_range(unit.text()));
                let between = first.zip(second).and_then(|(first, second)| unit.text().get(first.end..second.start));
                strings && between.is_some_and(|gap| gap.contains('\\'))
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
