//! What differs between the two results, and whether the change may merge with it.

use super::allow::Allowances;
use super::catalog::Shard;
use super::side::{Finding, Results};
use std::collections::{BTreeMap, BTreeSet};

/// Both results, and the rules whose fixture options the base binary refuses.
pub struct Outcome {
    pub base: Results,
    pub head: Results,
    pub refused: Vec<String>,
    /// The rules that report nothing on either side, by why.
    pub silent: super::cases::Silent,
}

/// How one rule differs.
#[derive(Debug, Default)]
pub struct RuleChange {
    pub gained: Vec<Finding>,
    pub lost: Vec<Finding>,
    pub added: bool,
    pub removed: bool,
}

/// A loss of a security rule: where, what was reported, and who accepted it.
#[derive(Debug)]
pub struct Loss {
    pub rule: String,
    /// `file:line:column` of the finding, or `removed` for a rule that is gone.
    pub place: String,
    pub before: Option<Finding>,
    pub accepted_by: Option<String>,
}

/// The differences, sorted into what fails.
#[derive(Debug, Default)]
pub struct Verdict {
    pub changes: BTreeMap<String, RuleChange>,
    pub losses: Vec<Loss>,
    /// Changed rules that no intended entry names.
    pub unnamed: BTreeSet<String>,
    /// Intended rules of the shard with their reason.
    pub named: BTreeMap<String, String>,
    /// Why one side did not analyse what the other did.
    pub broken: Vec<String>,
}

impl Verdict {
    pub fn passes(&self) -> bool {
        self.reasons().is_empty()
    }

    /// Why the change fails, worst first.
    pub fn reasons(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        let open = self.losses.iter().filter(|loss| loss.accepted_by.is_none()).count();
        if open > 0 {
            reasons.push(format!("{open} losses of security rules that no person accepted"));
        }
        reasons.extend(self.broken.iter().cloned());
        if !self.unnamed.is_empty() {
            let rules: Vec<&str> = self.unnamed.iter().map(String::as_str).collect();
            reasons.push(format!("changed but not named as intended: {}", rules.join(", ")));
        }
        reasons
    }
}

fn rank(finding: &Finding) -> (u8, u8) {
    let certainty = u8::from(finding.certainty != "low");
    let severity = match finding.severity.as_str() {
        "error" => 2,
        "warning" => 1,
        _ => 0,
    };
    (certainty, severity)
}

/// The findings of `left` beyond those of `right`, once for each extra report.
fn beyond(left: &BTreeMap<Finding, usize>, right: &BTreeMap<Finding, usize>) -> Vec<Finding> {
    left.iter()
        .flat_map(|(finding, count)| {
            let there = right.get(finding).copied().unwrap_or(0);
            std::iter::repeat_n(finding.clone(), count.saturating_sub(there))
        })
        .collect()
}

fn changes(shard: &Shard, outcome: &Outcome) -> BTreeMap<String, RuleChange> {
    let none = BTreeMap::new();
    let reported = outcome.base.findings.keys().chain(outcome.head.findings.keys());
    let rules: BTreeSet<&String> = shard.base.iter().chain(&shard.head).chain(reported).collect();
    let mut changes = BTreeMap::new();
    for rule in rules {
        let before = outcome.base.findings.get(rule).unwrap_or(&none);
        let after = outcome.head.findings.get(rule).unwrap_or(&none);
        let change = RuleChange {
            gained: beyond(after, before),
            lost: beyond(before, after),
            added: shard.head.contains(rule) && !shard.base.contains(rule),
            removed: shard.base.contains(rule) && !shard.head.contains(rule),
        };
        if !change.gained.is_empty() || !change.lost.is_empty() || change.added || change.removed {
            changes.insert(rule.clone(), change);
        }
    }
    changes
}

/// A lost finding is kept when a gained one at the same place reports it at least as strongly.
fn weakened(change: &RuleChange) -> Vec<Finding> {
    let mut stronger: Vec<&Finding> = change.gained.iter().collect();
    let mut lost = Vec::new();
    for before in &change.lost {
        let found = stronger.iter().position(|after| {
            (&after.file, after.line, after.column, &after.label)
                == (&before.file, before.line, before.column, &before.label)
                && rank(after).0 >= rank(before).0
                && rank(after).1 >= rank(before).1
        });
        match found {
            Some(at) => {
                stronger.remove(at);
            }
            None => lost.push(before.clone()),
        }
    }
    lost
}

/// Where a finding stands, as the accepted entries write it.
pub fn place(finding: &Finding) -> String {
    format!("{}:{}:{}", finding.file, finding.line, finding.column)
}

fn losses(shard: &Shard, changes: &BTreeMap<String, RuleChange>, allowances: &Allowances) -> Vec<Loss> {
    let mut losses = Vec::new();
    for (rule, change) in changes.iter().filter(|(rule, _)| shard.security.contains(*rule)) {
        let mut found: Vec<(String, Option<Finding>)> = weakened(change)
            .into_iter()
            .map(|finding| (place(&finding), Some(finding)))
            .collect();
        if change.removed {
            found.push(("removed".to_owned(), None));
        }
        losses.extend(found.into_iter().map(|(place, before)| {
            let key = (rule.clone(), place);
            let accepted_by = allowances.accepted.get(&key).map(|a| format!("{}: {}", a.person, a.reason));
            Loss { rule: key.0, place: key.1, before, accepted_by }
        }));
    }
    losses
}

/// What means that a side did not analyse what the other did.
fn broken(outcome: &Outcome, allowances: &Allowances) -> Vec<String> {
    let mut broken = Vec::new();
    for (side, here, there) in [("head", &outcome.head, &outcome.base), ("base", &outcome.base, &outcome.head)] {
        for error in here.errors.difference(&there.errors) {
            broken.push(format!("only the {side} binary fails to analyse: {error}"));
        }
    }
    let skipped = outcome.head.skipped != outcome.base.skipped;
    let fewer = outcome.head.analysed != outcome.base.analysed;
    if (skipped || fewer) && !allowances.intended.contains_key("skipped-files") {
        broken.push(format!(
            "the binaries analysed other files: {} and {}, left out only by base {:?}, only by head {:?}",
            outcome.base.analysed,
            outcome.head.analysed,
            outcome.base.skipped.difference(&outcome.head.skipped).collect::<Vec<_>>(),
            outcome.head.skipped.difference(&outcome.base.skipped).collect::<Vec<_>>(),
        ));
    }
    broken
}

/// A side with rules and no finding at all has not analysed anything, whatever it says.
fn empty(shard: &Shard, outcome: &Outcome) -> Vec<String> {
    let sides = [("base", &shard.base, &outcome.base), ("head", &shard.head, &outcome.head)];
    let silent = sides.iter().filter(|(_, rules, results)| !rules.is_empty() && results.findings.is_empty());
    silent.map(|(side, _, _)| format!("the {side} binary reports no finding at all: an empty run")).collect()
}

/// Compares the two results of a shard against what the change allows.
pub fn judge(shard: &Shard, outcome: &Outcome, allowances: &Allowances) -> Verdict {
    let changes = changes(shard, outcome);
    let losses = losses(shard, &changes, allowances);
    let unnamed = changes.keys().filter(|rule| !allowances.intended.contains_key(*rule)).cloned().collect();
    let named = allowances
        .intended
        .iter()
        .filter(|(rule, _)| shard.base.contains(*rule) || shard.head.contains(*rule) || changes.contains_key(*rule))
        .map(|(rule, reason)| (rule.clone(), reason.clone()))
        .collect();
    let mut broken = broken(outcome, allowances);
    broken.extend(empty(shard, outcome));
    Verdict { changes, losses, unnamed, named, broken }
}
