//! What every corpus test shares (#1031): the seeded sample of findings to label, the strict
//! reader of a labels file, the precision of a rule and its minimum per preset. The corpus tests
//! of the language crates include this file with `#[path]`; `tests/precision.rs` of this crate
//! tests it offline. A corpus test uses every item, so none is dead code.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisFinding, Certainty};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};

/// `WARD_CORPUS_CHANGED=a,b` (full rule ids): the corpus test runs only those rules and compares only their
/// rows with the committed report, as the pull-request job does for the rules a pull request changes.
pub fn changed() -> Option<BTreeSet<String>> {
    std::env::var("WARD_CORPUS_CHANGED").ok().map(|ids| ids.split(',').filter(|id| !id.is_empty()).map(str::to_owned).collect())
}

/// `rules` limited to the ids in `ids`.
pub fn limit_to(rules: Vec<RuleDefinition>, ids: &BTreeSet<String>) -> Vec<RuleDefinition> {
    rules.into_iter().filter(|rule| ids.contains(rule.id())).collect()
}

/// `rules` limited by `WARD_CORPUS_CHANGED`, all of them when it is not set.
pub fn limit(rules: Vec<RuleDefinition>) -> Vec<RuleDefinition> {
    match changed() {
        Some(ids) => limit_to(rules, &ids),
        None => rules,
    }
}

/// A finding's rule and its `file:line`.
pub type Place = (String, String);

/// A rule with at most this many findings has every one labelled; a rule with more, this many.
pub const SAMPLE: usize = 20;
/// The fixed seed of the sample: the same findings are drawn on every run and every machine.
const SEED: u64 = 0x1031;
/// The minimum precision, in percent, of a rule in `standard`, and of a rule only in `strict`.
const STANDARD_MINIMUM: u64 = 95;
const STRICT_MINIMUM: u64 = 90;
/// The minimum precision, in percent, of the low-certainty findings of a rule, in a preset or not (#1414).
const LOW_MINIMUM: u64 = 90;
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
    // `found` is ordered by rule first: read only the range of this rule, not every finding.
    let start = (rule.to_owned(), String::new());
    found.range(start..).take_while(|place| place.0 == rule).partition(|place| !low.contains(*place))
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
/// sample without a label, a false positive that `listed` leaves out, and a rule whose sure or whose
/// low-certainty findings are below their minimum precision. `listed` changes no precision. A finding of the sample without a label is the row to write, `rule | file:line | ? | `: replace `?` by tp, fp or un and add the reason. `needs_label` leaves out the findings a human reads in another way.
pub fn label_problems(
    rules: &[RuleDefinition],
    found: &BTreeSet<Place>,
    low: &BTreeSet<Place>,
    labels: &BTreeMap<Place, String>,
    listed: &BTreeSet<Place>,
    needs_label: impl Fn(&Place) -> bool,
) -> Vec<String> {
    // A run limited by `WARD_CORPUS_CHANGED` finds nothing of the other rules, so only the labels of its rules can be stale.
    let limited = changed();
    let mut problems: Vec<String> = labels
        .keys()
        .filter(|place| !found.contains(*place) && limited.as_ref().is_none_or(|ids| ids.contains(&place.0)))
        .map(|place| format!("label without a finding: {place:?}"))
        .collect();
    for rule in rules {
        let (high, guessed) = split(rule.id(), found, low);
        for group in [&high, &guessed] {
            let eligible: BTreeSet<String> = group.iter().filter(|place| needs_label(place)).map(|place| place.1.clone()).collect();
            problems.extend(
                sample(rule, &eligible)
                    .into_iter()
                    .filter(|place| !labels.contains_key(&(rule.id().to_owned(), place.clone())))
                    .map(|place| format!("{} | {place} | ? | ", rule.id())),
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
        let guesses = Tally::of(guessed.iter().copied(), labels);
        if let Some(precision) = guesses.precision()
            && precision < LOW_MINIMUM
        {
            problems.push(format!("{} has low-certainty {} (tp {}, fp {}), below the {LOW_MINIMUM} % of every rule", rule.id(), guesses.text(), guesses.tp, guesses.fp));
        }
    }
    problems
}

/// The places an approximation lists with a reason and an issue number; a row without one is not a listing.
pub fn approximations(text: &str) -> BTreeSet<Place> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.splitn(4, " | ").map(str::trim).collect::<Vec<_>>())
        .filter(|row| row.len() == 4 && row[3].split('#').skip(1).any(|n| n.starts_with(|c: char| c.is_ascii_digit())))
        .map(|row| (row[0].to_owned(), row[1].to_owned()))
        .collect()
}

/// The labels and the approximations of a corpus, from `<prefix>-labels.txt` and
/// `<prefix>-approximations.txt` in `folder`. A missing file reads as empty, so the first run lists
/// every finding to label; a label that is not valid fails.
pub fn read_corpus(folder: &Path, prefix: &str) -> (BTreeMap<Place, String>, BTreeSet<Place>) {
    let read = |kind: &str| fs::read_to_string(folder.join(format!("{prefix}-{kind}.txt"))).unwrap_or_default();
    let labels = parse_labels(&read("labels")).unwrap_or_else(|error| panic!("{prefix}-labels.txt: {error}"));
    (labels, approximations(&read("approximations")))
}

/// The places of the findings, one per rule, file and line, and among them those of low confidence.
pub fn found_places<'a>(findings: impl IntoIterator<Item = &'a AnalysisFinding>) -> (BTreeSet<Place>, BTreeSet<Place>) {
    let (mut found, mut low) = (BTreeSet::new(), BTreeSet::new());
    for finding in findings {
        let place = (finding.rule_id().to_owned(), format!("{}:{}", finding.file().unwrap_or_default(), finding.line().unwrap_or(0)));
        if finding.certainty() == Certainty::Low {
            low.insert(place.clone());
        }
        found.insert(place);
    }
    (found, low)
}
