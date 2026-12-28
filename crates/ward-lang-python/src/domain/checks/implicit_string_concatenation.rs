//! Strings joined over a backslash line continuation.
use super::helpers::of_kinds;
use super::support::Hit;
use crate::domain::places::Places;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Strings joined without an operator over a backslash line continuation.
#[must_use]
pub fn multi_line_implicit_string_concatenation(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    implicit_concatenations(root, unit, &Places::new(unit.text()))
}

/// The finder with the places of the file.
pub fn implicit_concatenations(root: &SyntaxNode, unit: &SourceUnit, places: &Places<'_>) -> Vec<Hit> {
    let continued = |pair: &[SyntaxNode]| {
        // Spans count code points; the text is sliced in bytes.
        let (first, second) = (places.range(&pair[0].span), places.range(&pair[1].span));
        let between = first.zip(second).and_then(|(first, second)| unit.text().get(first.end..second.start));
        between.is_some_and(|gap| gap.contains('\\'))
    };
    of_kinds(root, &["atom"])
        .into_iter()
        .filter(|visit| {
            visit.node.children.windows(2).any(|pair| pair.iter().all(|c| c.kind == "STRING") && continued(pair))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
