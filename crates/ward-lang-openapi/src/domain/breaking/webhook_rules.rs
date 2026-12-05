//! The rule about `webhooks` that went away.
use super::{BreakingFinding, BreakingRule, DocumentPair};

/// The webhook rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![BreakingRule::new("webhook-removed", removed)]
}

fn removed(pair: &DocumentPair) -> Vec<BreakingFinding> {
    let kept = pair.revision.parts().webhooks();
    let root = pair.revision.root();
    let at = root.get("webhooks").unwrap_or(root);
    pair.base
        .parts()
        .webhooks()
        .iter()
        .filter(|webhook| kept.iter().all(|other| other.key != webhook.key))
        .map(|webhook| {
            BreakingFinding::new(
                "webhook-removed",
                format!("webhook {} was removed", webhook.key),
                "",
                "",
                at,
            )
        })
        .collect()
}
