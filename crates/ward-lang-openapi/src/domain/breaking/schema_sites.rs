//! The places where an operation has a schema in both documents.
use super::operation_index::{self, Op};
use super::{DocumentPair, bodies, named_parts};
use crate::domain::document::DocNode;

/// A schema of the base and the one at the same place of the revision, in an operation.
pub struct Site {
    /// The operation of the revision.
    pub operation: Op,
    /// The schema of the base.
    pub base: DocNode,
    /// The schema of the revision.
    pub revision: DocNode,
}

struct Responses {
    base: DocNode,
    revision: DocNode,
}

/// The request body schemas of the media types both documents have.
#[must_use]
pub fn request_bodies(pair: &DocumentPair) -> Vec<Site> {
    operation_index::each(pair, |base, now| {
        match (bodies::request(&pair.base, base), bodies::request(&pair.revision, now)) {
            (Some(before), Some(after)) => body_sites(pair, now, &before, &after),
            _ => Vec::new(),
        }
    })
}

/// The response body schemas of the status codes and media types both documents have.
#[must_use]
pub fn response_bodies(pair: &DocumentPair) -> Vec<Site> {
    operation_index::each(pair, |base, now| {
        responses(pair, base, now)
            .iter()
            .flat_map(|response| body_sites(pair, now, &response.base, &response.revision))
            .collect()
    })
}

/// The schemas of the parameters both documents have, by place and name; only headers if asked.
#[must_use]
pub fn parameters(pair: &DocumentPair, headers_only: bool) -> Vec<Site> {
    operation_index::each(pair, |base, now| {
        let after = named_parts::parameters(&pair.revision, now);
        named_parts::parameters(&pair.base, base)
            .iter()
            .filter(|(key, _)| !headers_only || key.starts_with("header:"))
            .filter_map(|(key, before)| schemas(pair, before, after.get(key)))
            .map(|(first, second)| site(now, first, second))
            .collect()
    })
}

/// The schemas of the response headers both documents have.
#[must_use]
pub fn headers(pair: &DocumentPair) -> Vec<Site> {
    operation_index::each(pair, |base, now| {
        let mut sites = Vec::new();
        for response in responses(pair, base, now) {
            for header in named_parts::entries(&pair.base, &response.base, "headers") {
                let other = named_parts::entry(&pair.revision, &response.revision, "headers", &header.key);
                if let Some((first, second)) = schemas(pair, &header.value, other.as_ref()) {
                    sites.push(site(now, first, second));
                }
            }
        }
        sites
    })
}

fn responses(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<Responses> {
    let mut responses = Vec::new();
    for code in named_parts::entries(&pair.base, &base.node, "responses") {
        if let Some(other) = named_parts::entry(&pair.revision, &now.node, "responses", &code.key) {
            responses.push(Responses {
                base: pair.base.resolve(&code.value).clone(),
                revision: pair.revision.resolve(&other).clone(),
            });
        }
    }
    responses
}

fn body_sites(pair: &DocumentPair, now: &Op, before: &DocNode, after: &DocNode) -> Vec<Site> {
    let mut sites = Vec::new();
    for media in bodies::media_types(&pair.base, before) {
        let other = bodies::media_type(&pair.revision, after, &media.key);
        if let Some((first, second)) = other.and_then(|other| schemas(pair, &media.value, Some(&other))) {
            sites.push(site(now, first, second));
        }
    }
    sites
}

/// The schemas of two nodes that each have a `schema`, with references followed.
fn schemas(pair: &DocumentPair, before: &DocNode, after: Option<&DocNode>) -> Option<(DocNode, DocNode)> {
    let after = after?;
    let first = bodies::schema(&pair.base, pair.base.resolve(before))?;
    let second = bodies::schema(&pair.revision, pair.revision.resolve(after))?;
    Some((first, second))
}

fn site(now: &Op, base: DocNode, revision: DocNode) -> Site {
    Site {
        operation: now.clone(),
        base,
        revision,
    }
}
