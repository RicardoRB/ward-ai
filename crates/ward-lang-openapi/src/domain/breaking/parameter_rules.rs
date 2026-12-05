//! The rules about parameters that a request now has to send: new ones, and ones that became
//! required.
use super::operation_index::{self, Op};
use super::{BreakingFinding, BreakingRule, DocumentPair, bodies, named_parts};
use crate::domain::document::DocNode;

const PATH: &str = "path:";
const NEW_REQUIRED: &str = "new-required-request-parameter";
const DEFAULT_TO_EXISTING_PATH: &str = "new-required-request-default-parameter-to-existing-path";
const NEW_PATH: &str = "new-request-path-parameter";
const BECAME_REQUIRED: &str = "request-parameter-became-required";

/// The parameter rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        added_rule(NEW_REQUIRED),
        added_rule(DEFAULT_TO_EXISTING_PATH),
        added_rule(NEW_PATH),
        BreakingRule::new(BECAME_REQUIRED, |pair| {
            operation_index::each(pair, |base, now| required(pair, base, now))
        }),
    ]
}

fn added_rule(id: &'static str) -> BreakingRule {
    BreakingRule::new(id, move |pair| added(pair, id))
}

/// The parameters the revision declares and the base does not, reported under the id of their
/// kind.
fn added(pair: &DocumentPair, id: &str) -> Vec<BreakingFinding> {
    operation_index::each(pair, |base, now| {
        let before = named_parts::parameters(&pair.base, base);
        let path_level = named_parts::declared(&pair.revision, &now.path_item);
        named_parts::parameters(&pair.revision, now)
            .iter()
            .filter(|(key, parameter)| {
                !before.contains(key) && kind(key, parameter, &path_level) == id
            })
            .map(|(_, parameter)| finding(id, now, parameter))
            .collect()
    })
}

fn kind(key: &str, parameter: &DocNode, path_level: &named_parts::Params) -> &'static str {
    if key.starts_with(PATH) {
        NEW_PATH
    } else if !bodies::required(parameter) {
        ""
    } else if path_level.contains(key) {
        DEFAULT_TO_EXISTING_PATH
    } else {
        NEW_REQUIRED
    }
}

fn required(pair: &DocumentPair, base: &Op, now: &Op) -> Vec<BreakingFinding> {
    let after = named_parts::parameters(&pair.revision, now);
    named_parts::parameters(&pair.base, base)
        .iter()
        .filter_map(|(key, before)| {
            let parameter = after.get(key)?;
            (!bodies::required(before) && bodies::required(parameter)).then(|| {
                finding(BECAME_REQUIRED, now, parameter.get("required").unwrap_or(parameter))
            })
        })
        .collect()
}

fn finding(id: &str, now: &Op, at: &DocNode) -> BreakingFinding {
    BreakingFinding::on(id, &now.method, &now.path, at, &id.replace('-', " "))
}
