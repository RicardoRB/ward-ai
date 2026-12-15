//! Turns the `ward:build/*` part of `ward-rules.toml` into rule settings. Every problem is
//! collected, so one run reports them all; with any problem no rule runs. Tables of other gates
//! are left alone.

use super::build_policy::BuildPolicySetting;
use crate::domain::build_policy::BuildRule;
use std::collections::{HashMap, HashSet};
use ward_analysis_engine::application::selection::RuleConfigFile;
use ward_analysis_engine::domain::rule::OptionValue;

const STRICT: &str = "strict";
const PRESETS: [&str; 4] = ["none", "standard", STRICT, "agent"];
const NAME_PREFIX: &str = "build.";

/// The settings to run and the problems that stop the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub settings: Vec<BuildPolicySetting>,
    pub problems: Vec<String>,
}

/// The settings of a check with no configuration file: the `strict` rules.
pub fn defaults() -> Vec<BuildPolicySetting> {
    BuildRule::ALL.into_iter().filter(|rule| rule.strict()).map(|rule| BuildPolicySetting { rule, warning: false, options: HashMap::new() }).collect()
}

struct Problems {
    file: String,
    messages: Vec<String>,
}

impl Problems {
    fn add(&mut self, table: &str, key: &str, detail: &str) {
        let place = [table, key].iter().filter(|part| !part.is_empty()).fold(String::new(), |mut place, part| {
            place.push(' ');
            place.push_str(part);
            place
        });
        let separator = if place.is_empty() { " " } else { ": " };
        self.messages.push(format!("{}:{place}{separator}{detail}", self.file));
    }
}

pub fn resolve(file: &RuleConfigFile) -> Resolved {
    let mut problems = Problems { file: file.name().to_owned(), messages: file.problems().to_vec() };
    let selected = selected(file, &mut problems);
    let tables = tables(file, &mut problems);
    let settings = selected.iter().map(|rule| setting(*rule, tables.get(rule).map_or(&[][..], Vec::as_slice), &mut problems)).collect();
    for rule in tables.keys().filter(|rule| !selected.contains(rule)) {
        problems.add(&header(*rule), "", "the rule is not selected; add it to [select] include or remove this table");
    }
    let settings = if problems.messages.is_empty() { settings } else { Vec::new() };
    Resolved { settings, problems: problems.messages }
}

fn selected(file: &RuleConfigFile, problems: &mut Problems) -> Vec<BuildRule> {
    let select = file.select();
    let preset = select.preset.as_deref().unwrap_or("standard");
    if !PRESETS.contains(&preset) {
        problems.add("[select]", "preset", &format!("expected one of [{}], got \"{preset}\"", PRESETS.join(", ")));
    }
    let mut chosen: Vec<BuildRule> = Vec::new();
    if preset == STRICT || preset == "agent" {
        chosen.extend(BuildRule::ALL.into_iter().filter(|rule| rule.strict()));
    }
    for rule in named("include", &select.include, problems) {
        if !chosen.contains(&rule) {
            chosen.push(rule);
        }
    }
    let removed: HashSet<BuildRule> = named("exclude", &select.exclude, problems).into_iter().collect();
    chosen.retain(|rule| !removed.contains(rule));
    chosen
}

fn named(key: &str, names: &[String], problems: &mut Problems) -> Vec<BuildRule> {
    let mut rules = Vec::new();
    for name in names.iter().filter_map(|name| name.strip_prefix(NAME_PREFIX).map(|rest| (name, rest))) {
        match BuildRule::by_name(name.1) {
            Some(rule) => rules.push(rule),
            None => problems.add("[select]", key, &format!("unknown rule \"{}\"", name.0)),
        }
    }
    rules
}

fn tables(file: &RuleConfigFile, problems: &mut Problems) -> HashMap<BuildRule, Vec<(String, OptionValue)>> {
    let mut tables = HashMap::new();
    for (id, table) in file.rules() {
        let Some(name) = id.strip_prefix(crate::domain::build_policy::rule::PREFIX) else { continue };
        match BuildRule::by_name(name) {
            Some(rule) => {
                tables.insert(rule, table.clone());
            }
            None => problems.add(&format!("[rules.build.{name}]"), "", "unknown rule id"),
        }
    }
    tables
}

fn setting(rule: BuildRule, table: &[(String, OptionValue)], problems: &mut Problems) -> BuildPolicySetting {
    let mut warning = false;
    let mut options = HashMap::new();
    for (key, value) in table {
        match key.as_str() {
            "severity" => warning = is_warning(rule, value, problems),
            "exclude-paths" => problems.add(&header(rule), key, "build rules accept no suppression, so exclude-paths is refused"),
            _ => {
                if let Some(text) = option(rule, key, value, problems) {
                    options.insert(key.clone(), text);
                }
            }
        }
    }
    BuildPolicySetting { rule, warning, options }
}

fn is_warning(rule: BuildRule, value: &OptionValue, problems: &mut Problems) -> bool {
    match value {
        OptionValue::Text(text) if text == "warning" => true,
        OptionValue::Text(text) if text == "error" => false,
        other => {
            problems.add(&header(rule), "severity", &format!("expected \"error\" or \"warning\", got {other}"));
            false
        }
    }
}

fn option(rule: BuildRule, key: &str, value: &OptionValue, problems: &mut Problems) -> Option<String> {
    if !rule.options().contains(&key) {
        let known = rule.options();
        let own = if known.is_empty() { "no options".to_owned() } else { format!("options [{}]", known.join(", ")) };
        problems.add(&header(rule), key, &format!("unknown option; this rule has {own}, besides severity"));
        return None;
    }
    if let OptionValue::Text(text) = value
        && !text.is_empty()
        && text.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    {
        return Some(text.clone());
    }
    problems.add(&header(rule), key, &format!("expected a dotted version such as \"3.9\", got {value}"));
    None
}

fn header(rule: BuildRule) -> String {
    format!("[rules.build.{}]", rule.rule_name())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(text: &str) -> Resolved {
        resolve(&RuleConfigFile::parse("ward-rules.toml", &format!("version = 1\n{text}")))
    }

    fn names(resolved: &Resolved) -> Vec<&'static str> {
        resolved.settings.iter().map(|setting| setting.rule.rule_name()).collect()
    }

    #[test]
    fn without_a_file_the_strict_rules_run() {
        assert_eq!(defaults().len(), 4);
        assert!(defaults().iter().all(|setting| !setting.warning && setting.options.is_empty()));
    }

    #[test]
    fn the_preset_include_and_exclude_choose_the_rules() {
        assert!(names(&resolved("")).is_empty());
        let strict = resolved("[select]\npreset = \"strict\"\nexclude = [\"build.no-dynamic-version\", \"java.x\"]\ninclude = [\"build.dependency-convergence\", \"build.plugin-version-pinned\"]\n");
        assert_eq!(names(&strict), ["plugin-version-pinned", "minimum-build-tool-version", "duplicate-dependency-declaration", "dependency-convergence"]);
        assert_eq!(names(&resolved("[select]\npreset = \"agent\"\n")).len(), 4);
    }

    #[test]
    fn tables_set_severity_and_options() {
        let tuned = resolved("[select]\ninclude = [\"build.minimum-build-tool-version\", \"build.no-dynamic-version\"]\n[rules.build.minimum-build-tool-version]\nmaven = \"3.9\"\nseverity = \"warning\"\n[rules.build.no-dynamic-version]\nseverity = \"error\"\n");
        assert_eq!(tuned.problems, Vec::<String>::new());
        assert_eq!(tuned.settings[0].options["maven"], "3.9");
        assert!(tuned.settings[0].warning && !tuned.settings[1].warning);
    }

    #[test]
    fn every_problem_is_reported_and_stops_the_run() {
        let bad = resolved("[select]\npreset = \"loud\"\ninclude = [\"build.nope\", \"build.minimum-build-tool-version\", \"build.no-dynamic-version\"]\nexclude = [\"build.nada\"]\n[rules.build.minimum-build-tool-version]\nmaven = \"three\"\nmake = \"1\"\nseverity = \"fatal\"\n[rules.build.no-dynamic-version]\nexclude-paths = [\"x\"]\nmaven = \"3\"\n[rules.build.require-upper-bound]\n[rules.build.nonesuch]\n");
        assert!(bad.settings.is_empty());
        let text = bad.problems.join("\n");
        for expected in [
            "ward-rules.toml: [select] preset: expected one of [none, standard, strict, agent], got \"loud\"",
            "[select] include: unknown rule \"build.nope\"",
            "[select] exclude: unknown rule \"build.nada\"",
            "[rules.build.minimum-build-tool-version] maven: expected a dotted version such as \"3.9\", got three",
            "[rules.build.minimum-build-tool-version] make: unknown option; this rule has options [maven, gradle, npm, pnpm, yarn, bun, uv], besides severity",
            "[rules.build.minimum-build-tool-version] severity: expected \"error\" or \"warning\", got fatal",
            "[rules.build.no-dynamic-version] exclude-paths: build rules accept no suppression, so exclude-paths is refused",
            "[rules.build.no-dynamic-version] maven: unknown option; this rule has no options, besides severity",
            "[rules.build.require-upper-bound]: the rule is not selected; add it to [select] include or remove this table",
            "[rules.build.nonesuch]: unknown rule id",
        ] {
            assert!(text.contains(expected), "missing: {expected}\n{text}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_reports_its_own_problem() {
        let broken = resolved("[");
        assert!(broken.settings.is_empty() && broken.problems.len() == 1);
    }
}
