//! Applies the `[select]` table: the rules of the preset, kept to the listed languages and
//! categories, plus `include`, minus `exclude`.
use super::RuleConflict;
use super::config_file::Select;
use super::problems::{Problems, list};
use crate::domain::language;
use crate::domain::rule::{PresetVersion, RuleCapability, RuleDefinition, RulePreset};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::AnalysisLanguage;

const SELECT: &str = "[select]";
const DEFAULT_PRESET: &str = "standard";
const BUILD_PREFIX: &str = "build.";

/// The selected rules in catalog order. A value that names nothing, or a rule written as its id, is
/// a problem.
pub(super) fn selected<'a>(
    select: &Select,
    catalog: &'a [RuleDefinition],
    conflicts: &[RuleConflict],
    problems: &mut Problems,
) -> Vec<&'a RuleDefinition> {
    let preset = preset(select, problems);
    let pin = preset_version(select, problems);
    let languages = languages(select, problems);
    let categories = categories(select, catalog, problems);
    let mut chosen: Vec<&RuleDefinition> = catalog
        .iter()
        .filter(|rule| keeps(rule, preset, pin, &languages, &categories))
        .collect();
    for rule in known("include", &select.include, catalog, problems) {
        if !chosen.iter().any(|c| c.id() == rule.id()) {
            chosen.push(rule);
        }
    }
    for rule in known("exclude", &select.exclude, catalog, problems) {
        chosen.retain(|c| c.id() != rule.id());
    }
    report_conflicts(&chosen, conflicts, problems);
    chosen
}

fn keeps(
    rule: &RuleDefinition,
    preset: RulePreset,
    pin: Option<PresetVersion>,
    languages: &BTreeSet<AnalysisLanguage>,
    categories: &BTreeSet<String>,
) -> bool {
    rule.capability() == RuleCapability::Text
        || (preset.selects(rule)
            && pin.is_none_or(|version| rule.preset_since() <= version)
            && (languages.is_empty() || languages.iter().any(|l| rule.covers(*l)))
            && (categories.is_empty() || categories.contains(rule.category())))
}

/// Rejects a selection that holds both rules of a contradicting pair.
fn report_conflicts(
    chosen: &[&RuleDefinition],
    conflicts: &[RuleConflict],
    problems: &mut Problems,
) {
    let has = |id: &str| chosen.iter().any(|rule| rule.id() == id);
    for pair in conflicts.iter().filter(|p| has(&p.first) && has(&p.second)) {
        let detail = format!(
            "\"{}\" and \"{}\" contradict each other ({}); exclude one of them",
            pair.first, pair.second, pair.reason
        );
        problems.add(SELECT, "include", &detail);
    }
}

fn preset(select: &Select, problems: &mut Problems) -> RulePreset {
    let key = select.preset.as_deref().unwrap_or(DEFAULT_PRESET);
    RulePreset::by_key(key).unwrap_or_else(|| {
        let keys: Vec<&str> = RulePreset::all().iter().map(|p| p.key()).collect();
        problems.add(
            SELECT,
            "preset",
            &format!("expected one of {}, got \"{key}\"", list(&keys)),
        );
        RulePreset::None
    })
}

/// The release `preset-version` pins the preset to; a value that is no version of a release that
/// supports the key, or of one later than this binary, is a problem.
fn preset_version(select: &Select, problems: &mut Problems) -> Option<PresetVersion> {
    let text = select.preset_version.as_deref()?;
    let (first, current) = (PresetVersion::FIRST, PresetVersion::current());
    match PresetVersion::parse(text).filter(|version| (first..=current).contains(version)) {
        Some(version) => {
            log::debug!("event=preset-pinned version={version}");
            Some(version)
        }
        None => {
            let detail = format!(
                "expected a Ward version from {first} to {current} written major.minor.patch, got \"{text}\""
            );
            problems.add(SELECT, "preset-version", &detail);
            None
        }
    }
}

fn languages(select: &Select, problems: &mut Problems) -> BTreeSet<AnalysisLanguage> {
    let mut languages = BTreeSet::new();
    for name in &select.languages {
        match language::by_key(&name.to_lowercase()) {
            Some(found) => {
                languages.insert(found);
            }
            None => {
                let keys: Vec<&str> = language::all().iter().map(|l| language::key(*l)).collect();
                problems.add(
                    SELECT,
                    "languages",
                    &format!("unknown language \"{name}\"; expected {}", list(&keys)),
                );
            }
        }
    }
    languages
}

fn categories(
    select: &Select,
    catalog: &[RuleDefinition],
    problems: &mut Problems,
) -> BTreeSet<String> {
    let known: BTreeSet<&str> = catalog.iter().map(RuleDefinition::category).collect();
    let mut categories = BTreeSet::new();
    for category in &select.categories {
        if known.contains(category.as_str()) {
            categories.insert(category.clone());
        } else {
            let names: Vec<&str> = known.iter().copied().filter(|n| !n.is_empty()).collect();
            problems.add(
                SELECT,
                "categories",
                &format!(
                    "unknown category \"{category}\"; expected one of {}",
                    list(&names)
                ),
            );
        }
    }
    categories
}

fn known<'a>(
    key: &str,
    names: &[String],
    catalog: &'a [RuleDefinition],
    problems: &mut Problems,
) -> Vec<&'a RuleDefinition> {
    let mut rules = Vec::new();
    for name in names.iter().filter(|name| !name.starts_with(BUILD_PREFIX)) {
        if let Some((_, rest)) = name.split_once(':') {
            problems.add(SELECT, key, &write_dotted(name, rest));
            continue;
        }
        let id = format!("ward:{}", name.replacen('.', "/", 1));
        match catalog.iter().find(|rule| rule.id() == id) {
            Some(rule) => rules.push(rule),
            None => problems.add(SELECT, key, &format!("unknown rule \"{name}\"")),
        }
    }
    rules
}

/// The problem of a rule written as its id, `ward:<language>/<rule-name>`.
fn write_dotted(id: &str, rest: &str) -> String {
    format!(
        "\"{id}\": name the rule <language>.<rule-name>; write \"{}\"",
        rest.replace('/', ".")
    )
}
