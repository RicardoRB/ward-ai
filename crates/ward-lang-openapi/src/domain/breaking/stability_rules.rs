//! The rules about `x-stability-level`: an invalid level, a level that went down.
use super::lifecycle::STABILITY;
use crate::domain::document::DocNode;
use super::subjects::{self, Subject};
use super::{BreakingFinding, BreakingRule, DocumentPair};

const LEVELS: [&str; 4] = ["draft", "alpha", "beta", "stable"];

type Subjects = fn(&DocumentPair) -> Vec<Subject>;

/// The stability rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        BreakingRule::new("api-invalid-stability-level", invalid_everywhere),
        decreased_rule("api-stability-decreased", subjects::operations),
        decreased_rule("request-property-stability-decreased", subjects::request_properties),
        decreased_rule("response-property-stability-decreased", subjects::response_properties),
    ]
}

fn invalid_everywhere(pair: &DocumentPair) -> Vec<BreakingFinding> {
    let places: [Subjects; 3] = [
        subjects::operations,
        subjects::request_properties,
        subjects::response_properties,
    ];
    places
        .iter()
        .flat_map(|subjects| subjects(pair))
        .filter_map(|subject| invalid(&subject))
        .collect()
}

fn decreased_rule(id: &'static str, subjects: Subjects) -> BreakingRule {
    BreakingRule::new(id, move |pair| {
        subjects(pair)
            .iter()
            .filter_map(|subject| decreased(id, subject))
            .collect()
    })
}

fn invalid(subject: &Subject) -> Option<BreakingFinding> {
    let level = subject.revision.get(STABILITY)?;
    let before = subject.base.get(STABILITY).map(|node| node.text.as_str());
    if before == Some(level.text.as_str()) || LEVELS.contains(&level.text.as_str()) {
        return None;
    }
    let message = format!(
        "the stability level '{}' is not draft, alpha, beta or stable",
        level.text
    );
    Some(subject.finding("api-invalid-stability-level", level, &message))
}

fn decreased(id: &str, subject: &Subject) -> Option<BreakingFinding> {
    let before = rank(&subject.base)?;
    let after = rank(&subject.revision)?;
    if after >= before {
        return None;
    }
    let at = subject.revision.get(STABILITY).unwrap_or(&subject.revision);
    let message = format!(
        "the stability level decreased from {} to {}",
        LEVELS[before], LEVELS[after]
    );
    Some(subject.finding(id, at, &message))
}

/// The rank of the level; absent means stable, an invalid level has no rank.
fn rank(node: &DocNode) -> Option<usize> {
    let text = node.get(STABILITY).map_or("stable", |level| level.text.as_str());
    LEVELS.iter().position(|level| *level == text)
}
