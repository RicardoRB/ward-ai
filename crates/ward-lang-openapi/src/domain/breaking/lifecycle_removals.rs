//! The rules about removing a parameter or a property that was deprecated with a sunset date still
//! to come.
use super::changes::{Direction, Pair, SchemaDiff, SchemaSides};
use super::operation_index;
use super::schema_sites::{self, Site};
use super::{BreakingFinding, BreakingRule, CivilDate, DocumentPair, lifecycle, named_parts};
use crate::domain::document::{DocNode, Entry};

const PARAMETER_ID: &str = "request-parameter-removed-before-sunset";
const REQUEST_ID: &str = "request-property-removed-before-sunset";
const RESPONSE_ID: &str = "response-required-property-removed-before-sunset";

/// The removal rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        BreakingRule::new(PARAMETER_ID, parameters),
        BreakingRule::new(REQUEST_ID, |pair| {
            properties(pair, &schema_sites::request_bodies(pair), Direction::Request)
        }),
        BreakingRule::new(RESPONSE_ID, |pair| {
            properties(pair, &schema_sites::response_bodies(pair), Direction::Response)
        }),
    ]
}

fn parameters(pair: &DocumentPair) -> Vec<BreakingFinding> {
    operation_index::each(pair, |base, now| {
        let after = named_parts::parameters(&pair.revision, now);
        named_parts::parameters(&pair.base, base)
            .iter()
            .filter(|(key, before)| !after.contains(key) && early(before, pair.today))
            .map(|_| {
                BreakingFinding::on(
                    PARAMETER_ID,
                    &now.method,
                    &now.path,
                    &now.node,
                    "the parameter was removed before its sunset date",
                )
            })
            .collect()
    })
}

fn properties(pair: &DocumentPair, sites: &[Site], direction: Direction) -> Vec<BreakingFinding> {
    let sides = SchemaSides::new(pair, direction);
    let id = if direction == Direction::Request { REQUEST_ID } else { RESPONSE_ID };
    let mut findings = Vec::new();
    for site in sites {
        for schemas in with_root(&sides, site) {
            for property in removed(&schemas, direction, pair.today) {
                let at = schemas.revision.get("properties").unwrap_or(&schemas.revision);
                let message = format!(
                    "the property {} was removed before its sunset date",
                    property.key
                );
                findings.push(BreakingFinding::on(
                    id,
                    &site.operation.method,
                    &site.operation.path,
                    at,
                    &message,
                ));
            }
        }
    }
    findings
}

fn with_root(sides: &SchemaSides, site: &Site) -> Vec<Pair> {
    let mut pairs = SchemaDiff::nested(sides, &site.base, &site.revision);
    pairs.push(Pair {
        base: site.base.clone(),
        revision: site.revision.clone(),
    });
    pairs
}

/// The properties of the base schema that the revision lacks and that were to end later.
fn removed(schemas: &Pair, direction: Direction, today: CivilDate) -> Vec<Entry> {
    let Some(properties) = schemas.base.get("properties") else {
        return Vec::new();
    };
    properties
        .entries
        .iter()
        .filter(|property| {
            let gone = schemas
                .revision
                .get("properties")
                .and_then(|kept| kept.get(&property.key))
                .is_none();
            gone && early(&property.value, today) && wanted(&schemas.base, property, direction)
        })
        .cloned()
        .collect()
}

/// A response only cares about the properties it promised to send.
fn wanted(base: &DocNode, property: &Entry, direction: Direction) -> bool {
    direction == Direction::Request
        || base
            .get("required")
            .is_some_and(|required| required.items.iter().any(|item| item.text == property.key))
}

/// Whether the node is deprecated with a sunset date after today.
fn early(node: &DocNode, today: CivilDate) -> bool {
    lifecycle::sunset_day(node).is_some_and(|date| date > today)
}
