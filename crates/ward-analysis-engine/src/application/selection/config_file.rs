//! What `ward-rules.toml` says, before it is checked against the rules that exist. The reader checks
//! the shape of the file; the resolver checks the rules, options and values.
use super::problems::{Problems, list};
use crate::application::deprecation::{DEPRECATED_KEYS, DeprecatedKey, migrate_with};
use crate::domain::language;
use crate::domain::rule::{OptionValue, target_version};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use toml::{Table, Value};

/// The file name at the project root, used when no path is configured.
pub const DEFAULT_NAME: &str = "ward-rules.toml";

const SUPPORTED_VERSION: i64 = 1;
const TOP_LEVEL: [&str; 5] = ["version", "select", "exclude", "rules", "target-version"];
const SELECT_KEYS: [&str; 6] = ["preset", "preset-version", "languages", "categories", "include", "exclude"];

/// The `[select]` table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Select {
    /// The file the table is in, named by every problem.
    pub file: String,
    /// `none`, `standard`, `strict` or `agent`; none for the default `standard`.
    pub preset: Option<String>,
    /// The Ward release whose preset rules are kept, as `major.minor.patch`; none for all of them.
    pub preset_version: Option<String>,
    /// The languages to keep, or none for every language.
    pub languages: Vec<String>,
    /// The categories to keep, or none for every category.
    pub categories: Vec<String>,
    /// The rules to add, written `<language>.<rule-name>`.
    pub include: Vec<String>,
    /// The rules to remove, written `<language>.<rule-name>`.
    pub exclude: Vec<String>,
}

/// One rule table: the rule id and its keys in file order.
pub type RuleTable = (String, Vec<(String, OptionValue)>);

/// A read `ward-rules.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleConfigFile {
    name: String,
    select: Select,
    exclude_paths: Vec<String>,
    target_versions: Vec<(AnalysisLanguage, u32)>,
    rules: Vec<RuleTable>,
    problems: Vec<String>,
}

impl RuleConfigFile {
    /// A file that only reports `problem`.
    #[must_use]
    pub fn unusable(name: &str, problem: &str) -> Self {
        Self {
            name: name.to_owned(),
            select: Select {
                file: name.to_owned(),
                ..Select::default()
            },
            exclude_paths: Vec::new(),
            target_versions: Vec::new(),
            rules: Vec::new(),
            problems: vec![format!("{name}: {problem}")],
        }
    }

    /// Reads `text`, which is the file called `name`. Every shape problem is kept, not raised.
    #[must_use]
    pub fn parse(name: &str, text: &str) -> Self {
        Self::parse_with(name, text, DEPRECATED_KEYS)
    }

    /// [`Self::parse`] with the given deprecated keys, which are moved to their replacements.
    #[must_use]
    pub fn parse_with(name: &str, text: &str, deprecated: &[DeprecatedKey]) -> Self {
        log::debug!("event=rule-config-read file={name}");
        let mut toml: Table = match text.parse() {
            Ok(table) => table,
            Err(error) => {
                let detail = match crate::application::toml_error::parts(text, &error) {
                    Some((message, line, column)) => format!("not valid TOML at line {line}, column {column}: {message}"),
                    None => format!("not valid TOML: {}", error.message().lines().next().unwrap_or_default()),
                };
                return Self::unusable(name, &detail);
            }
        };
        migrate_with(deprecated, DEFAULT_NAME, &mut toml);
        let mut problems = Problems::new(name, &[]);
        for key in toml.keys().filter(|key| !TOP_LEVEL.contains(&key.as_str())) {
            problems.add(
                "",
                key,
                &format!("unknown key; expected {}", list(&TOP_LEVEL)),
            );
        }
        version(&toml, &mut problems);
        let rules = read_rules(&toml, &mut problems);
        let select = read_select(name, &toml, &mut problems);
        let exclude_paths = read_exclude(&toml, &mut problems);
        let target_versions = read_target_versions(&toml, &mut problems);
        Self {
            name: name.to_owned(),
            select,
            exclude_paths,
            target_versions,
            rules,
            problems: problems.messages().to_vec(),
        }
    }

    /// The path of the file.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The `[select]` table.
    #[must_use]
    pub const fn select(&self) -> &Select {
        &self.select
    }

    /// The globs of `[exclude] paths`: the files no rule looks at and `ward format` leaves alone.
    #[must_use]
    pub fn exclude_paths(&self) -> &[String] {
        &self.exclude_paths
    }

    /// The `[target-version]` table: the language version the project targets, per language, which
    /// replaces the one read from the build files.
    #[must_use]
    pub fn target_versions(&self) -> &[(AnalysisLanguage, u32)] {
        &self.target_versions
    }

    /// The rule tables in file order.
    #[must_use]
    pub fn rules(&self) -> &[RuleTable] {
        &self.rules
    }

    /// The shape problems, each naming the file, table and key.
    #[must_use]
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The file cut to the rule tables whose id `rule` accepts and the `[select]` include and
    /// exclude entries `entry` accepts; the shape problems stay.
    #[must_use]
    pub fn restricted(&self, rule: impl Fn(&str) -> bool, entry: impl Fn(&str) -> bool) -> Self {
        let keep = |names: &[String]| names.iter().filter(|name| entry(name)).cloned().collect();
        Self {
            name: self.name.clone(),
            select: Select {
                include: keep(&self.select.include),
                exclude: keep(&self.select.exclude),
                ..self.select.clone()
            },
            exclude_paths: self.exclude_paths.clone(),
            target_versions: self.target_versions.clone(),
            rules: self.rules.iter().filter(|(id, _)| rule(id)).cloned().collect(),
            problems: self.problems.clone(),
        }
    }

    /// The table header of rule `id`, such as `[rules.java.method-length]`.
    #[must_use]
    pub fn header(id: &str) -> String {
        let after = id.split_once(':').map_or(id, |(_, rest)| rest);
        format!("[rules.{}]", after.replace('/', "."))
    }
}

/// A value as a message shows it: strings quoted.
pub(super) fn show(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        other => other.to_string(),
    }
}

fn version(toml: &Table, problems: &mut Problems) {
    let found = toml.get("version");
    if found.and_then(Value::as_integer) != Some(SUPPORTED_VERSION) {
        let got = found.map_or_else(|| "null".to_owned(), show);
        problems.add(
            "",
            "version",
            &format!("expected {SUPPORTED_VERSION}, got {got}"),
        );
    }
}

fn read_select(name: &str, toml: &Table, problems: &mut Problems) -> Select {
    let mut select = Select {
        file: name.to_owned(),
        ..Select::default()
    };
    let Some(value) = toml.get("select") else {
        return select;
    };
    let Some(table) = value.as_table() else {
        problems.add("", "select", "expected a table");
        return select;
    };
    for key in table
        .keys()
        .filter(|key| !SELECT_KEYS.contains(&key.as_str()))
    {
        problems.add(
            "[select]",
            key,
            &format!("unknown key; expected {}", list(&SELECT_KEYS)),
        );
    }
    select.preset = text(table, "preset", problems);
    select.preset_version = text(table, "preset-version", problems);
    select.languages = strings(table, "languages", problems);
    select.categories = strings(table, "categories", problems);
    select.include = strings(table, "include", problems);
    select.exclude = strings(table, "exclude", problems);
    select
}

fn read_exclude(toml: &Table, problems: &mut Problems) -> Vec<String> {
    let Some(value) = toml.get("exclude") else {
        return Vec::new();
    };
    let Some(table) = value.as_table() else {
        problems.add("", "exclude", "expected a table");
        return Vec::new();
    };
    for key in table.keys().filter(|key| key.as_str() != "paths") {
        problems.add("[exclude]", key, "unknown key; expected \"paths\"");
    }
    let Some(paths) = table.get("paths") else {
        return Vec::new();
    };
    let items: Option<Vec<String>> = paths
        .as_array()
        .and_then(|items| items.iter().map(|i| i.as_str().map(str::to_owned)).collect());
    items.unwrap_or_else(|| {
        problems.add("[exclude]", "paths", &format!("expected a list of glob strings, got {}", show(paths)));
        Vec::new()
    })
}

/// `[target-version]`: a language name and a version, written as a string (`python = "3.9"`) or an
/// integer (`java = 17`).
fn read_target_versions(toml: &Table, problems: &mut Problems) -> Vec<(AnalysisLanguage, u32)> {
    let Some(value) = toml.get("target-version") else {
        return Vec::new();
    };
    let Some(table) = value.as_table() else {
        problems.add("", "target-version", "expected a table");
        return Vec::new();
    };
    let known = target_version::languages();
    let mut versions = Vec::new();
    for (key, entry) in table {
        let language = language::by_key(key).filter(|_| known.contains(&key.as_str()));
        let text = match entry {
            Value::String(text) => Some(text.clone()),
            Value::Integer(number) => Some(number.to_string()),
            _ => None,
        };
        match (language, text.as_deref().and_then(|text| target_version::parse(language?, text))) {
            (Some(language), Some(version)) => versions.push((language, version)),
            (None, _) => problems.add("[target-version]", key, &format!("unknown language; expected {}", list(&known))),
            (Some(_), None) => problems.add("[target-version]", key, &format!("expected a version such as \"3.9\" or 17, got {}", show(entry))),
        }
    }
    versions
}

fn text(table: &Table, key: &str, problems: &mut Problems) -> Option<String> {
    let value = table.get(key)?;
    if let Some(text) = value.as_str() {
        return Some(text.to_owned());
    }
    problems.add(
        "[select]",
        key,
        &format!("expected a string, got {}", show(value)),
    );
    None
}

fn strings(table: &Table, key: &str, problems: &mut Problems) -> Vec<String> {
    let Some(value) = table.get(key) else {
        return Vec::new();
    };
    let items: Option<Vec<String>> = value.as_array().and_then(|items| {
        items
            .iter()
            .map(|i| i.as_str().map(str::to_owned))
            .collect()
    });
    items.unwrap_or_else(|| {
        problems.add(
            "[select]",
            key,
            &format!("expected a list of strings, got {}", show(value)),
        );
        Vec::new()
    })
}

fn read_rules(toml: &Table, problems: &mut Problems) -> Vec<RuleTable> {
    let mut rules = Vec::new();
    let Some(value) = toml.get("rules") else {
        return rules;
    };
    let Some(table) = value.as_table() else {
        problems.add("", "rules", "expected a table of rule tables");
        return rules;
    };
    for (key, entry) in table {
        if key.contains(':') {
            quoted_rule(key, problems);
        } else {
            group(key, entry, &mut rules, problems);
        }
    }
    rules
}

/// `[rules."ward:<group>/<name>"]` is not a rule table name.
fn quoted_rule(id: &str, problems: &mut Problems) {
    let dotted = id
        .split_once(':')
        .map_or(id, |(_, rest)| rest)
        .replace('/', ".");
    let detail = format!("name the table [rules.<language>.<rule-name>]; write [rules.{dotted}]");
    problems.add(&format!("[rules.\"{id}\"]"), "", &detail);
}

fn group(group: &str, entry: &Value, rules: &mut Vec<RuleTable>, problems: &mut Problems) {
    let Some(entries) = entry.as_table() else {
        problems.add("", "rules", &format!("[rules.{group}] must be a table"));
        return;
    };
    for (rule, options) in entries {
        match options.as_table() {
            Some(table) => rules.push((format!("ward:{group}/{rule}"), values(table))),
            None => problems.add(&format!("[rules.{group}]"), rule, "must be a rule table"),
        }
    }
}

fn values(table: &Table) -> Vec<(String, OptionValue)> {
    table
        .iter()
        .map(|(key, value)| (key.clone(), option_value(value)))
        .collect()
}

fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        Value::Table(table) => OptionValue::Table(values(table)),
        other => OptionValue::Text(
            other
                .as_str()
                .map_or_else(|| other.to_string(), str::to_owned),
        ),
    }
}

/// A configured value as a message shows it: strings quoted.
pub(super) fn show_option(value: &OptionValue) -> String {
    match value {
        OptionValue::Text(text) => format!("\"{text}\""),
        other => other.to_string(),
    }
}
