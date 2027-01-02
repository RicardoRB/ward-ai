//! The report: the losses of security rules first and apart, then every changed rule with every
//! finding it gained and lost. No list is cut.

use super::allow::{ACCEPTED, INTENDED};
use super::catalog::Shard;
use super::judge::{Outcome, RuleChange, Verdict, place};
use super::passes::NOT_COMPARED;
use super::side::{Finding, Results};
use crate::run::say;
use std::io::Write;

fn count(results: &Results) -> usize {
    results.findings.values().flat_map(|found| found.values()).sum()
}

fn line(finding: &Finding) -> String {
    let label = if finding.label.is_empty() { String::new() } else { format!(" ({})", finding.label) };
    format!("{} {} {}{label}", place(finding), finding.certainty, finding.severity)
}

fn losses(verdict: &Verdict, out: &mut dyn Write) {
    if verdict.losses.is_empty() {
        return;
    }
    say!(out, "\nSECURITY RULES THAT REPORT LESS");
    for loss in &verdict.losses {
        let what = loss.before.as_ref().map_or_else(|| "the rule is gone".to_owned(), line);
        let state = loss.accepted_by.as_ref().map_or_else(
            || "NOT ACCEPTED".to_owned(),
            |by| format!("accepted by {by}"),
        );
        say!(out, "  {} lost {what} [{state}]", loss.rule);
    }
    let open: Vec<_> = verdict.losses.iter().filter(|loss| loss.accepted_by.is_none()).collect();
    if open.is_empty() {
        return;
    }
    say!(
        out,
        "\nOnly a person can accept a loss: add a line for each to a new file in {ACCEPTED}/, with\n\
         your name and reason in place of the <...>. Naming the rule as intended is not enough."
    );
    for loss in open {
        say!(out, "  {} | {} | <your name> | <why this loss is right>", loss.rule, loss.place);
    }
}

fn rule(rule: &str, change: &RuleChange, verdict: &Verdict, out: &mut dyn Write) {
    let kind = match (change.added, change.removed) {
        (true, _) => " [rule added]",
        (_, true) => " [rule removed]",
        _ => "",
    };
    let state = verdict.named.get(rule).map_or_else(
        || "NOT NAMED".to_owned(),
        |reason| format!("intended: {reason}"),
    );
    say!(out, "{rule}{kind}: +{} -{} [{state}]", change.gained.len(), change.lost.len());
    for finding in &change.lost {
        say!(out, "  - {}", line(finding));
    }
    for finding in &change.gained {
        say!(out, "  + {}", line(finding));
    }
}

/// The rules that a loss could not show in, counted even when there is none.
fn silent(outcome: &Outcome, out: &mut dyn Write) {
    let count: usize = outcome.silent.values().map(Vec::len).sum();
    say!(
        out,
        "{count} rules report nothing on either side, on the tree and on their fixture cases: a loss in them cannot show, a gain would."
    );
    for (why, rules) in &outcome.silent {
        say!(out, "  {}: {why}: {}", rules.len(), rules.join(", "));
    }
}

/// What the comparison of this shard cannot see.
fn limits(shard: &Shard, outcome: &Outcome, out: &mut dyn Write) {
    silent(outcome, out);
    if shard.name == "build" {
        say!(out, "Not compared, they run a build tool: {}", NOT_COMPARED.join(", "));
    }
    if !outcome.refused.is_empty() {
        say!(
            out,
            "Compared without their fixture options, which the base binary refuses: {}",
            outcome.refused.join(", ")
        );
    }
    for error in outcome.base.errors.intersection(&outcome.head.errors) {
        say!(out, "Both binaries fail to analyse: {error}");
    }
}

/// Writes the report of one shard.
pub fn write(shard: &Shard, outcome: &Outcome, verdict: &Verdict, out: &mut dyn Write) {
    say!(
        out,
        "findings of {}: base ran {} rules and reports {} findings, head ran {} and reports {}",
        shard.name,
        shard.base.len(),
        count(&outcome.base),
        shard.head.len(),
        count(&outcome.head)
    );
    limits(shard, outcome, out);
    losses(verdict, out);
    if !verdict.broken.is_empty() {
        say!(out, "\nNOT COMPARABLE");
        for reason in &verdict.broken {
            say!(out, "  {reason}");
        }
    }
    if verdict.changes.is_empty() {
        if verdict.broken.is_empty() {
            say!(out, "every finding is the same");
        }
        return;
    }
    say!(out, "\nCHANGED RULES: {}", verdict.changes.len());
    for (id, change) in &verdict.changes {
        rule(id, change, verdict, out);
    }
    for unchanged in verdict.named.keys().filter(|name| !verdict.changes.contains_key(*name)) {
        say!(out, "{unchanged}: named as intended, but nothing changed");
    }
    if !verdict.unnamed.is_empty() {
        say!(out, "\nName the rules the change means to move in a new file in {INTENDED}/:");
        for id in &verdict.unnamed {
            say!(out, "  {id} | <why the change moves it>");
        }
    }
}
