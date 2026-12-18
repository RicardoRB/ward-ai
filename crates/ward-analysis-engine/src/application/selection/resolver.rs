//! Turns a [`RuleConfigFile`] and the rules that exist into the [`RuleSet`] to run. Every problem
//! is collected, so one run reports them all; with any problem no rule is returned.
use super::config_file::show_option;
use super::config_file::{RuleConfigFile, RuleTable};
use super::global_exclude::GlobalExcludes;
use super::problems::Problems;
use super::selector::selected;
use super::{RuleConflict, RuleSet};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::{OptionValue, RuleDefinition, apply_options, exclude_glob};
use ward_analysis_api::domain::ir::AnalysisSeverity;

/// The rule option that carries the Java release.
pub const JAVA_RELEASE_OPTION: &str = "java-release";
const BUILD_RULES: &str = "ward:build/";

struct Resolver<'a> {
    catalog: &'a [RuleDefinition],
    release: u32,
    problems: Problems,
    excludes: Vec<(String, Vec<JavaRegex>)>,
    configured: Vec<RuleDefinition>,
}

pub(super) fn resolve(
    file: &RuleConfigFile,
    catalog: &[RuleDefinition],
    release: u32,
    conflicts: &[RuleConflict],
) -> RuleSet {
    let mut resolver = Resolver {
        catalog,
        release,
        problems: Problems::new(file.name(), file.problems()),
        excludes: Vec::new(),
        configured: Vec::new(),
    };
    resolver.run(file, conflicts)
}

/// `rule` with its `java-release` option set to `release`; a rule without the option is unchanged.
fn with_default(rule: &RuleDefinition, release: u32) -> RuleDefinition {
    if rule.option(JAVA_RELEASE_OPTION).is_none() {
        return rule.clone();
    }
    let value = OptionValue::Integer(i64::from(release));
    apply_options(rule, &[(JAVA_RELEASE_OPTION.to_owned(), value)]).unwrap_or_else(|_| rule.clone())
}

impl Resolver<'_> {
    fn run(&mut self, file: &RuleConfigFile, conflicts: &[RuleConflict]) -> RuleSet {
        let chosen = selected(file.select(), self.catalog, conflicts, &mut self.problems);
        let ids: Vec<String> = chosen.iter().map(|rule| rule.id().to_owned()).collect();
        for rule in chosen.iter().filter(|rule| rule.runs_on(self.release)) {
            self.configured.push(with_default(rule, self.release));
        }
        for table in file.rules() {
            self.tune(table, &ids);
        }
        let global = GlobalExcludes::compile(file.exclude_paths(), &mut self.problems);
        if self.problems.is_empty() {
            return RuleSet::new(
                std::mem::take(&mut self.configured),
                std::mem::take(&mut self.excludes),
                Vec::new(),
            )
            .with_global_excludes(global);
        }
        log::debug!(
            "event=rule-config problems={}",
            self.problems.messages().len()
        );
        RuleSet::new(Vec::new(), Vec::new(), self.problems.messages().to_vec())
    }

    fn tune(&mut self, (id, table): &RuleTable, selected: &[String]) {
        if id.starts_with(BUILD_RULES) {
            return;
        }
        let where_ = RuleConfigFile::header(id);
        let rule = self.catalog.iter().find(|r| r.id() == id);
        match rule {
            Some(rule) if selected.contains(id) => self.tune_selected(rule, &where_, table),
            Some(_) => self.problems.add(
                &where_,
                "",
                "the rule is not selected; add it to [select] include or remove this table",
            ),
            None => self.problems.add(&where_, "", "unknown rule id"),
        }
    }

    fn tune_selected(
        &mut self,
        rule: &RuleDefinition,
        where_: &str,
        table: &[(String, OptionValue)],
    ) {
        let mut options: Vec<(String, OptionValue)> = Vec::new();
        let mut severity = rule.severity();
        for (key, value) in table {
            match key.as_str() {
                "severity" => severity = self.severity(where_, value, severity),
                "exclude-paths" => self.exclude_paths(rule.id(), where_, value),
                _ if self.option(rule, where_, key, value) => {
                    options.push((key.clone(), value.clone()))
                }
                _ => {}
            }
        }
        if rule.option(JAVA_RELEASE_OPTION).is_some()
            && !options.iter().any(|(k, _)| k == JAVA_RELEASE_OPTION)
        {
            options.push((
                JAVA_RELEASE_OPTION.to_owned(),
                OptionValue::Integer(i64::from(self.release)),
            ));
        }
        self.apply(rule, where_, severity, &options);
    }

    fn severity(
        &mut self,
        where_: &str,
        value: &OptionValue,
        current: AnalysisSeverity,
    ) -> AnalysisSeverity {
        match value {
            OptionValue::Text(text) if text == "error" => AnalysisSeverity::Error,
            OptionValue::Text(text) if text == "warning" => AnalysisSeverity::Warning,
            _ => {
                let detail = format!(
                    "expected \"error\" or \"warning\", got {}",
                    show_option(value)
                );
                self.problems.add(where_, "severity", &detail);
                current
            }
        }
    }

    fn exclude_paths(&mut self, id: &str, where_: &str, value: &OptionValue) {
        let globs: Option<Vec<&str>> = match value {
            OptionValue::List(items) => items
                .iter()
                .map(|item| {
                    if let OptionValue::Text(text) = item {
                        Some(text.as_str())
                    } else {
                        None
                    }
                })
                .collect(),
            _ => None,
        };
        let Some(globs) = globs else {
            let detail = format!(
                "expected a list of glob strings, got {}",
                show_option(value)
            );
            self.problems.add(where_, "exclude-paths", &detail);
            return;
        };
        let matchers: Vec<JavaRegex> = globs
            .iter()
            .filter_map(|glob| self.compile(where_, glob))
            .collect();
        self.excludes.retain(|(known, _)| known != id);
        self.excludes.push((id.to_owned(), matchers));
    }

    fn compile(&mut self, where_: &str, glob: &str) -> Option<JavaRegex> {
        match exclude_glob(glob) {
            Ok(regex) => Some(regex),
            Err(_) => {
                self.problems
                    .add(where_, "exclude-paths", &format!("invalid glob \"{glob}\""));
                None
            }
        }
    }

    /// Whether `key` is a declared option whose value is allowed.
    fn option(
        &mut self,
        rule: &RuleDefinition,
        where_: &str,
        key: &str,
        value: &OptionValue,
    ) -> bool {
        let Some(option) = rule.option(key) else {
            let declared: Vec<&str> = rule.options().iter().map(|o| o.name()).collect();
            let has = if declared.is_empty() {
                "no options".to_owned()
            } else {
                format!("options {}", super::problems::list(&declared))
            };
            let detail =
                format!("unknown option; this rule has {has}, besides severity and exclude-paths");
            self.problems.add(where_, key, &detail);
            return false;
        };
        match option.problem(value) {
            Some(detail) => {
                self.problems.add(where_, key, &detail);
                false
            }
            None => true,
        }
    }

    fn apply(
        &mut self,
        rule: &RuleDefinition,
        where_: &str,
        severity: AnalysisSeverity,
        options: &[(String, OptionValue)],
    ) {
        match apply_options(rule, options) {
            Ok(tuned) if rule.runs_on(self.release) => {
                let tuned = tuned.with_severity(severity);
                match self.configured.iter().position(|r| r.id() == rule.id()) {
                    Some(at) => self.configured[at] = tuned,
                    None => self.configured.push(tuned),
                }
            }
            Ok(_) => {}
            Err(error) => self.problems.add(where_, "", &error.to_string()),
        }
    }
}
