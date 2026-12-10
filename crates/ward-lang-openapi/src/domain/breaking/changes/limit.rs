//! The numeric limits of a schema: a bound that was set or got tighter in a request, or was unset
//! or got looser in a response.
use super::{Direction, SchemaChange, SchemaSides};
use crate::domain::breaking::decimal;
use crate::domain::document::DocNode;
use std::cmp::Ordering;

/// A limit keyword, the name of its checks and whether a bigger value is the tighter one.
struct Limit {
    name: &'static str,
    keyword: &'static str,
    tighter_when_bigger: bool,
}

const fn limit(name: &'static str, keyword: &'static str, tighter_when_bigger: bool) -> Limit {
    Limit {
        name,
        keyword,
        tighter_when_bigger,
    }
}

const LIMITS: [Limit; 12] = [
    limit("max", "maximum", false),
    limit("min", "minimum", true),
    limit("exclusive-max", "exclusiveMaximum", false),
    limit("exclusive-min", "exclusiveMinimum", true),
    limit("max-length", "maxLength", false),
    limit("min-length", "minLength", true),
    limit("max-items", "maxItems", false),
    limit("min-items", "minItems", true),
    limit("max-properties", "maxProperties", false),
    limit("min-properties", "minProperties", true),
    limit("max-contains", "maxContains", false),
    limit("min-contains", "minContains", true),
];

/// The limit changes of one schema pair.
pub fn changes(sides: &SchemaSides, base: &DocNode, revision: &DocNode) -> Vec<SchemaChange> {
    LIMITS
        .iter()
        .filter_map(|limit| change(sides, base, revision, limit))
        .collect()
}

fn change(
    sides: &SchemaSides,
    base: &DocNode,
    revision: &DocNode,
    limit: &Limit,
) -> Option<SchemaChange> {
    let before = base.get(limit.keyword);
    let after = revision.get(limit.keyword);
    if sides.request() && before.is_none() {
        return after.map(|node| SchemaChange::new(format!("{}-set", limit.name), node));
    }
    if !sides.request() && after.is_none() {
        return before.map(|_| SchemaChange::new(format!("{}-unset", limit.name), revision));
    }
    moved(sides, limit, before?, after?)
}

fn moved(
    sides: &SchemaSides,
    limit: &Limit,
    before: &DocNode,
    after: &DocNode,
) -> Option<SchemaChange> {
    let order = decimal::compare(&after.text, &before.text)?;
    let tighter = if limit.tighter_when_bigger {
        order == Ordering::Greater
    } else {
        order == Ordering::Less
    };
    let looser = order != Ordering::Equal && !tighter;
    let hurts = if sides.request() { tighter } else { looser };
    hurts.then(|| {
        SchemaChange::new(
            format!("{}-{}", limit.name, word(limit, sides.direction())),
            after,
        )
    })
}

/// The word of the check: the value of a request moved to the tighter side, or a response's
/// looser.
fn word(limit: &Limit, direction: Direction) -> &'static str {
    if limit.tighter_when_bigger == (direction == Direction::Request) {
        "increased"
    } else {
        "decreased"
    }
}
