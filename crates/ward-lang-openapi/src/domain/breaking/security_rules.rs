//! The rules about who may call an operation: the security requirements it ends up with, global or
//! its own.
use super::operation_index::{self, Op};
use super::{BreakingFinding, BreakingRule};
use crate::domain::document::{DocNode, OpenApiDocument};

const SECURITY: &str = "security";

type Check = fn(&Effective, &Effective) -> Option<String>;

/// The security rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        operations("api-security-removed", removed),
        operations("api-security-scope-added", scope_added),
        operations("api-security-anonymous-access-removed", anonymous_removed),
    ]
}

/// The security requirements an operation ends up with, where they are written.
struct Effective {
    node: Option<DocNode>,
    alternatives: Vec<DocNode>,
}

impl Effective {
    fn anonymous(&self) -> bool {
        self.alternatives.is_empty()
            || self.alternatives.iter().any(|alternative| alternative.entries.is_empty())
    }

    fn alternative(&self, key: &str) -> Option<&DocNode> {
        self.alternatives
            .iter()
            .find(|candidate| !candidate.entries.is_empty() && self::key(candidate) == key)
    }
}

fn effective(document: &OpenApiDocument, operation: &Op) -> Effective {
    let own = operation
        .node
        .get(SECURITY)
        .map(|node| document.resolve(node).clone());
    let node = own.or_else(|| document.root().get(SECURITY).cloned());
    let alternatives = node.as_ref().map_or_else(Vec::new, |node| node.items.clone());
    Effective { node, alternatives }
}

fn operations(id: &'static str, check: Check) -> BreakingRule {
    BreakingRule::new(id, move |pair| {
        operation_index::each(pair, |base, now| {
            let before = effective(&pair.base, base);
            let after = effective(&pair.revision, now);
            check(&before, &after)
                .map(|message| {
                    let at = after.node.as_ref().unwrap_or(&now.node);
                    BreakingFinding::on(id, &now.method, &now.path, at, &message)
                })
                .into_iter()
                .collect()
        })
    })
}

/// The schemes a requirement names, sorted, as its identity.
fn key(alternative: &DocNode) -> String {
    let mut names: Vec<&str> = alternative.entries.iter().map(|entry| entry.key.as_str()).collect();
    names.sort_unstable();
    names.join("+")
}

fn removed(before: &Effective, after: &Effective) -> Option<String> {
    if after.alternatives.is_empty() {
        return None;
    }
    before
        .alternatives
        .iter()
        .filter(|alternative| !alternative.entries.is_empty())
        .find(|alternative| after.alternative(&key(alternative)).is_none())
        .map(|alternative| format!("the security requirement {} was removed", key(alternative)))
}

fn scope_added(before: &Effective, after: &Effective) -> Option<String> {
    before.alternatives.iter().find_map(|alternative| {
        let now = after.alternative(&key(alternative))?;
        adds_scope(alternative, now)
            .then(|| format!("a scope was added to the security requirement {}", key(alternative)))
    })
}

fn adds_scope(before: &DocNode, after: &DocNode) -> bool {
    after.entries.iter().any(|entry| {
        entry.value.items.iter().any(|scope| {
            !before
                .get(&entry.key)
                .is_some_and(|old| old.items.iter().any(|item| item.text == scope.text))
        })
    })
}

fn anonymous_removed(before: &Effective, after: &Effective) -> Option<String> {
    (before.anonymous() && !after.anonymous())
        .then(|| "unauthenticated requests are no longer accepted".to_owned())
}
