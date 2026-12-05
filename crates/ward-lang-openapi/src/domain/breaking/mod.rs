//! The breaking-change rules of the OpenAPI diff: one rule per error-level check of the pinned
//! oasdiff list that Ward implements, grouped in families by what they compare.

mod bodies;
mod breaking_rule;
mod changes;
mod civil_date;
mod decimal;
mod document_pair;
mod finding;
mod lifecycle;
mod lifecycle_removals;
mod media_type_names;
mod named_parts;
mod operation_index;
mod parameter_rules;
mod removal_rules;
mod request_body_rules;
mod response_media_type_rules;
mod response_rules;
mod response_scope;
mod same_nodes;
mod schema_kinds;
mod schema_rules;
mod schema_sites;
mod security_rules;
mod security_scheme_rules;
mod stability_rules;
mod subjects;
mod sunset_rules;
mod webhook_rules;

pub use breaking_rule::BreakingRule;
pub use civil_date::CivilDate;
pub use document_pair::DocumentPair;
pub use finding::BreakingFinding;

/// Every rule, in the order of its family.
#[must_use]
pub fn all() -> Vec<BreakingRule> {
    let mut rules = Vec::new();
    rules.extend(removal_rules::rules());
    rules.extend(sunset_rules::rules());
    rules.extend(stability_rules::rules());
    rules.extend(webhook_rules::rules());
    rules.extend(request_body_rules::rules());
    rules.extend(schema_rules::rules());
    rules.extend(lifecycle_removals::rules());
    rules.extend(parameter_rules::rules());
    rules.extend(response_rules::rules());
    rules.extend(response_media_type_rules::rules());
    rules.extend(security_rules::rules());
    rules.extend(security_scheme_rules::rules());
    rules
}

/// Runs every rule on `pair` and returns the findings, rule after rule.
#[must_use]
pub fn run(pair: &DocumentPair) -> Vec<BreakingFinding> {
    all().iter().flat_map(|rule| rule.check(pair)).collect()
}
