//! The rules about what an operation answers: statuses, media types and headers that went.
use super::response_scope::{self, ResponseScope};
use super::{BreakingFinding, BreakingRule, bodies, named_parts};

const RESPONSES: &str = "responses";
const SUCCESS_LENGTH: usize = 3;

/// The response rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        response_scope::rule("response-success-status-removed", status_removed),
        response_scope::rule("response-body-media-type-schema-removed", schema_removed),
        response_scope::rule("required-response-header-removed", |scope| headers(scope, true)),
        response_scope::rule("response-header-became-optional", |scope| headers(scope, false)),
    ]
}

fn is_success(code: &str) -> bool {
    code.len() == SUCCESS_LENGTH && code.starts_with('2') && code.bytes().all(|b| b.is_ascii_digit())
}

fn status_removed(scope: &ResponseScope) -> Vec<BreakingFinding> {
    let (base, revision) = (&scope.pair.base, &scope.pair.revision);
    let at = scope.now.node.get(RESPONSES).unwrap_or(&scope.now.node);
    named_parts::entries(base, &scope.base.node, RESPONSES)
        .iter()
        .filter(|code| {
            is_success(&code.key)
                && named_parts::entry(revision, &scope.now.node, RESPONSES, &code.key).is_none()
        })
        .map(|code| scope.at(at, &format!("the success status {} was removed", code.key)))
        .collect()
}

fn schema_removed(scope: &ResponseScope) -> Vec<BreakingFinding> {
    let (base, revision) = (&scope.pair.base, &scope.pair.revision);
    let mut findings = Vec::new();
    for answer in scope.answers() {
        for media in bodies::media_types(base, &answer.base) {
            let Some(other) = bodies::media_type(revision, &answer.revision, &media.key) else {
                continue;
            };
            if bodies::schema(base, base.resolve(&media.value)).is_some()
                && bodies::schema(revision, &other).is_none()
            {
                let message = format!("the schema of the media type {} was removed", media.key);
                findings.push(scope.at(&other, &message));
            }
        }
    }
    findings
}

fn headers(scope: &ResponseScope, removed: bool) -> Vec<BreakingFinding> {
    let (base, revision) = (&scope.pair.base, &scope.pair.revision);
    let mut findings = Vec::new();
    for answer in scope.answers() {
        for header in named_parts::entries(base, &answer.base, "headers") {
            if !bodies::required(base.resolve(&header.value)) {
                continue;
            }
            let other = named_parts::entry(revision, &answer.revision, "headers", &header.key)
                .map(|node| revision.resolve(&node).clone());
            match other {
                None if removed => {
                    let at = answer.revision.get("headers").unwrap_or(&answer.revision);
                    let message = format!("the required header {} was removed", header.key);
                    findings.push(scope.at(at, &message));
                }
                Some(other) if !removed && !bodies::required(&other) => {
                    let message = format!("the header {} became optional", header.key);
                    findings.push(scope.at(&other, &message));
                }
                _ => {}
            }
        }
    }
    findings
}
