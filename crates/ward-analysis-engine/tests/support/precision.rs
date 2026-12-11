//! What every corpus test shares (#1031): the seeded sample of findings to label, the strict
//! reader of a labels file, the precision of a rule and its minimum per preset. The corpus tests
//! of the language crates include this file with `#[path]`; `tests/precision.rs` of this crate
//! tests it offline. A corpus test uses every item, so none is dead code.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};

/// A finding's rule and its `file:line`.
pub type Place = (String, String);

/// A rule with at most this many findings has every one labelled; a rule with more, this many.
pub const SAMPLE: usize = 20;
/// The fixed seed of the sample: the same findings are drawn on every run and every machine.
const SEED: u64 = 0x1031;
/// The minimum precision, in percent, of a rule in `standard`, and of a rule only in `strict`.
const STANDARD_MINIMUM: u64 = 95;
const STRICT_MINIMUM: u64 = 90;
const VERDICTS: [&str; 3] = ["tp", "fp", "un"];
const SECURITY: &str = "security";

/// A 64-bit FNV-1a hash of the seed and the parts, finished with a mixing step so that places
/// that differ in one character land far apart.
fn rank(rule: &str, place: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325 ^ SEED;
    for byte in rule.bytes().chain([0]).chain(place.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash ^ (hash >> 33)
}

/// The places of `rule` to label: all when the rule is a security rule or has at most `SAMPLE`
/// findings, else `SAMPLE` of them by seeded rank, not by path order and not by input order.
pub fn sample(rule: &RuleDefinition, places: &BTreeSet<String>) -> BTreeSet<String> {
    if rule.category() == SECURITY || places.len() <= SAMPLE {
        return places.clone();
    }
    let mut ranked: Vec<(u64, &String)> = places.iter().map(|place| (rank(rule.id(), place), place)).collect();
    ranked.sort();
    ranked.into_iter().take(SAMPLE).map(|(_, place)| place.clone()).collect()
}

/// The verdict of each labelled place. Every row is `rule | file:line | tp, fp or un | reason`;
/// a row with another verdict, or with no reason, is an error naming its line.
pub fn parse_labels(text: &str) -> Result<BTreeMap<Place, String>, String> {
    let mut labels = BTreeMap::new();
    for (number, line) in text.lines().enumerate().filter(|(_, line)| !line.starts_with('#') && !line.trim().is_empty()) {
        let parts: Vec<&str> = line.splitn(4, " | ").map(str::trim).collect();
        let [rule, place, verdict, reason] = parts[..] else {
            return Err(format!("label line {} has no reason: {line}", number + 1));
        };
        if !VERDICTS.contains(&verdict) {
            return Err(format!("label line {} has the verdict `{verdict}`, not tp, fp or un", number + 1));
        }
        if reason.is_empty() {
            return Err(format!("label line {} has an empty reason: {line}", number + 1));
        }
        labels.insert((rule.to_owned(), place.to_owned()), verdict.to_owned());
    }
    Ok(labels)
}

/// The labelled findings of a rule, by verdict.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub tp: usize,
    pub fp: usize,
    pub un: usize,
}

impl Tally {
    fn of<'a>(places: impl Iterator<Item = &'a Place>, labels: &BTreeMap<Place, String>) -> Self {
        let mut tally = Self::default();
        for verdict in places.filter_map(|place| labels.get(place)) {
            match verdict.as_str() {
                "tp" => tally.tp += 1,
                "fp" => tally.fp += 1,
                _ => tally.un += 1,
            }
        }
        tally
    }

    /// `tp / (tp + fp)` in whole percent, rounded down; `None` when nothing is decided.
    pub fn precision(self) -> Option<u64> {
        let decided = (self.tp + self.fp) as u64;
        (decided > 0).then(|| self.tp as u64 * 100 / decided)
    }

    fn text(self) -> String {
        self.precision().map_or_else(|| "precision -".to_owned(), |percent| format!("precision {percent} %"))
    }

    fn columns(self) -> String {
        format!("tp {} | fp {} | un {} | {}", self.tp, self.fp, self.un, self.text())
    }
}

/// The minimum precision, in percent, of a rule: 95 in `standard`, 90 when only `strict` selects
/// it, none for a rule in no preset.
pub fn minimum(rule: &RuleDefinition) -> Option<u64> {
    if RulePreset::Standard.selects(rule) {
        Some(STANDARD_MINIMUM)
    } else {
        RulePreset::Strict.selects(rule).then_some(STRICT_MINIMUM)
    }
}

/// The places of a rule that Ward is sure of, then those it guessed (`low`).
fn split<'a>(rule: &str, found: &'a BTreeSet<Place>, low: &BTreeSet<Place>) -> (Vec<&'a Place>, Vec<&'a Place>) {
    found.iter().filter(|place| place.0 == rule).partition(|place| !low.contains(*place))
}

/// The report line of a rule: its findings, then the labelled tp, fp, un and precision of the
/// findings Ward is sure of, then the same columns for its low-confidence findings, apart.
pub fn rule_line(rule: &RuleDefinition, found: &BTreeSet<Place>, low: &BTreeSet<Place>, labels: &BTreeMap<Place, String>) -> String {
    let (high, guessed) = split(rule.id(), found, low);
    let (sure, unsure) = (Tally::of(high.iter().copied(), labels), Tally::of(guessed.iter().copied(), labels));
    let labelled = |tally: Tally| tally.tp + tally.fp + tally.un;
    let prefix = if rule.category() == SECURITY { "security | " } else { "" };
    format!(
        "{prefix}{} | findings {} | labelled {} | {} | low {} | low labelled {} | low {}",
        rule.id(),
        high.len() + guessed.len(),
        labelled(sure),
        sure.columns(),
        guessed.len(),
        labelled(unsure),
        unsure.columns()
    )
}

/// Every problem of the labels against the findings: a label without a finding, a finding of the
/// sample without a label, a false positive that `listed` leaves out, and a rule below its minimum
/// precision. `needs_label` leaves out the findings a human reads in another way.
pub fn label_problems(
    rules: &[RuleDefinition],
    found: &BTreeSet<Place>,
    low: &BTreeSet<Place>,
    labels: &BTreeMap<Place, String>,
    listed: &BTreeSet<Place>,
    needs_label: impl Fn(&Place) -> bool,
) -> Vec<String> {
    let mut problems: Vec<String> =
        labels.keys().filter(|place| !found.contains(*place)).map(|place| format!("label without a finding: {place:?}")).collect();
    for rule in rules {
        let (high, guessed) = split(rule.id(), found, low);
        for group in [&high, &guessed] {
            let eligible: BTreeSet<String> = group.iter().filter(|place| needs_label(place)).map(|place| place.1.clone()).collect();
            problems.extend(
                sample(rule, &eligible)
                    .into_iter()
                    .filter(|place| !labels.contains_key(&(rule.id().to_owned(), place.clone())))
                    .map(|place| format!("{} | {place}: in the sample and not labelled", rule.id())),
            );
        }
        problems.extend(
            high.iter()
                .filter(|place| labels.get(**place).is_some_and(|verdict| verdict == "fp") && !listed.contains(**place))
                .map(|place| format!("{} | {}: false positive not listed in the approximations", place.0, place.1)),
        );
        let tally = Tally::of(high.iter().copied(), labels);
        if let (Some(least), Some(precision)) = (minimum(rule), tally.precision())
            && precision < least
        {
            problems.push(format!("{} has {} (tp {}, fp {}), below the {least} % of its preset", rule.id(), tally.text(), tally.tp, tally.fp));
        }
    }
    problems
}
