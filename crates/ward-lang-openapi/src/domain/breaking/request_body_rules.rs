//! The rules about the request body of an operation: added, required, removed, its media types.
use super::operation_index::{self, Op};
use super::{BreakingFinding, BreakingRule, DocumentPair, bodies};
use crate::domain::document::DocNode;

type Check = fn(&DocumentPair, &Op, &Op) -> Vec<BreakingFinding>;

/// The request body rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        rule("request-body-added-required", added),
        rule("request-body-became-required", required),
        rule("request-body-removed", removed),
        rule("request-body-media-type-removed", type_removed),
        rule("request-body-media-type-schema-added", schema_added),
    ]
}

fn rule(id: &'static str, check: Check) -> BreakingRule {
    BreakingRule::new(id, move |pair| {
        operation_index::each(pair, |base, now| check(pair, base, now))
    })
}

fn added(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    let body = bodies::request(&pair.revision, now);
    match body {
        Some(body)
            if bodies::request(&pair.base, base).is_none() && bodies::required(&body) =>
        {
            one("request-body-added-required", now, &body, "a required request body was added")
        }
        _ => Vec::new(),
    }
}

fn required(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    match (bodies::request(&pair.base, base), bodies::request(&pair.revision, now)) {
        (Some(before), Some(after)) if !bodies::required(&before) && bodies::required(&after) => {
            let at = after.get("required").unwrap_or(&after);
            one("request-body-became-required", now, at, "the request body became required")
        }
        _ => Vec::new(),
    }
}

fn removed(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    if bodies::request(&pair.base, base).is_some() && bodies::request(&pair.revision, now).is_none()
    {
        return one("request-body-removed", now, &now.node, "the request body was removed");
    }
    Vec::new()
}

fn type_removed(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    let (Some(before), Some(after)) =
        (bodies::request(&pair.base, base), bodies::request(&pair.revision, now))
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for media in bodies::media_types(&pair.base, &before) {
        if bodies::media_type(&pair.revision, &after, &media.key).is_none() {
            let at = after.get("content").unwrap_or(&after);
            let message = format!("the request body media type {} was removed", media.key);
            findings.extend(one("request-body-media-type-removed", now, at, &message));
        }
    }
    findings
}

fn schema_added(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    let (Some(before), Some(after)) =
        (bodies::request(&pair.base, base), bodies::request(&pair.revision, now))
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for media in bodies::media_types(&pair.revision, &after) {
        let old = bodies::media_type(&pair.base, &before, &media.key);
        let schema = bodies::schema(&pair.revision, &media.value);
        let had_none = old.is_some_and(|old| bodies::schema(&pair.base, &old).is_none());
        if had_none && schema.is_some() {
            let at = media.value.get("schema").unwrap_or(&media.value);
            let message = format!("the request body media type {} got a schema", media.key);
            findings.extend(one("request-body-media-type-schema-added", now, at, &message));
        }
    }
    findings
}

fn one(id: &str, operation: &Op, at: &DocNode, message: &str) -> Vec<BreakingFinding> {
    vec![BreakingFinding::on(id, &operation.method, &operation.path, at, message)]
}
