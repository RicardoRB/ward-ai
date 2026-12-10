//! The rules about the media types of a response that the revision still answers: one that went,
//! became a more general name, changed its parameters.
use super::response_scope::{self, ResponseScope};
use super::{BreakingFinding, BreakingRule, bodies, media_type_names};

/// The response media type rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        response_scope::rule("response-media-type-removed", |scope| names(scope, false)),
        response_scope::rule("response-media-type-name-generalized", |scope| names(scope, true)),
        response_scope::rule("response-media-type-parameter-changed", |scope| {
            parameters(scope, true)
        }),
        response_scope::rule("response-media-type-parameter-removed", |scope| {
            parameters(scope, false)
        }),
    ]
}

/// The media types of the base that the revision lacks, or that it only has in a general name.
fn names(scope: &ResponseScope, generalized: bool) -> Vec<BreakingFinding> {
    let pair = scope.pair;
    let mut findings = Vec::new();
    for answer in scope.answers() {
        let kept: Vec<String> = bodies::media_types(&pair.revision, &answer.revision)
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        for media in bodies::media_types(&pair.base, &answer.base) {
            if counterpart(&kept, &media.key)
                || media_type_names::generalized_to(&media.key, &kept).is_some() != generalized
            {
                continue;
            }
            let at = answer.revision.get("content").unwrap_or(&answer.revision);
            let message = format!(
                "the response {} no longer has the media type {}",
                answer.code, media.key
            );
            findings.push(scope.at(at, &message));
        }
    }
    findings
}

/// Whether `kept` has `name` or `name` with other parameters.
fn counterpart(kept: &[String], name: &str) -> bool {
    let essence = media_type_names::essence(name);
    kept.iter()
        .any(|entry| entry == name || media_type_names::essence(entry) == essence)
}

fn parameters(scope: &ResponseScope, changed: bool) -> Vec<BreakingFinding> {
    let pair = scope.pair;
    let mut findings = Vec::new();
    for answer in scope.answers() {
        let kept = bodies::media_types(&pair.revision, &answer.revision);
        for media in bodies::media_types(&pair.base, &answer.base) {
            let essence = media_type_names::essence(&media.key);
            let other = kept.iter().find(|other| {
                other.key != media.key
                    && media_type_names::essence(&other.key) == essence
                    && media_type_names::differs(&media.key, &other.key, changed)
            });
            if let Some(other) = other {
                let message = format!(
                    "the media type parameters of {} are now {}",
                    media.key, other.key
                );
                findings.push(scope.at(&other.value, &message));
            }
        }
    }
    findings
}
