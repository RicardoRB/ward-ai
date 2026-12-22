//! `ward rules`: lists and shows the bundled rules and enables or disables them in
//! `ward-rules.toml`.

use super::analysis::RuleConfigurationFiles;
use crate::domain::config::WardError;
use crate::domain::rules_edit;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::selection::{bundled_conflicts, select, RuleConfigFile, RuleSet, Select};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_native_gates::domain::build_policy::BuildRule;

/// The category of the build policy rules.
const BUILD_CATEGORY: &str = "build";
/// Longest edit distance at which an unknown id gets a suggestion.
const MAX_DISTANCE: usize = 3;

/// The `ward-rules.toml` of a project as text.
pub trait RuleSelectionStore {
    /// The text of the file, or none when the project has no such file.
    ///
    /// # Errors
    /// Fails when the file exists and cannot be read.
    fn read(&self, root: &Path) -> Result<Option<String>, WardError>;

    /// Replaces the file; it never leaves a half-written one.
    ///
    /// # Errors
    /// Fails when the text is not TOML or the file cannot be written.
    fn save(&self, root: &Path, text: &str) -> Result<(), WardError>;
}

/// One option of a rule as `ward rules show` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionView {
    pub name: String,
    pub kind: String,
    pub default: Option<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub values: Vec<String>,
}

/// One rule as `ward rules list` and `show` print it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleView {
    pub id: String,
    pub languages: Vec<String>,
    pub category: String,
    pub presets: Vec<String>,
    pub description: String,
    pub options: Vec<OptionView>,
}

/// The rules `ward rules list` keeps.
#[derive(Debug, Default)]
pub struct RuleFilter {
    preset: Option<RulePreset>,
    language: Option<AnalysisLanguage>,
    category: Option<String>,
    selected: bool,
}

/// The languages by their lower case names, in the order of the 0.12.x error message.
const LANGUAGES: [AnalysisLanguage; 10] = [
    AnalysisLanguage::Java,
    AnalysisLanguage::Kotlin,
    AnalysisLanguage::TypeScript,
    AnalysisLanguage::JavaScript,
    AnalysisLanguage::Python,
    AnalysisLanguage::Swift,
    AnalysisLanguage::Rust,
    AnalysisLanguage::CSharp,
    AnalysisLanguage::OpenApi,
    AnalysisLanguage::Android,
];

fn language_name(language: AnalysisLanguage) -> String {
    format!("{language:?}").to_lowercase()
}

impl RuleFilter {
    /// # Errors
    /// Fails, naming the allowed values, when the preset or the language is unknown.
    pub fn parse(preset: Option<&str>, language: Option<&str>, category: Option<&str>, selected: bool) -> Result<RuleFilter, WardError> {
        Ok(RuleFilter {
            preset: preset.map(preset_of).transpose()?,
            language: language.map(language_of).transpose()?,
            category: category.map(str::to_owned),
            selected,
        })
    }
}

fn preset_of(key: &str) -> Result<RulePreset, WardError> {
    if let Some(preset) = RulePreset::by_key(key) {
        return Ok(preset);
    }
    let mut keys: Vec<&str> = RulePreset::all().iter().map(|preset| preset.key()).collect();
    keys.sort_unstable();
    Err(WardError(format!("--preset must be one of none, {}; got \"{key}\"", keys.join(", "))))
}

fn language_of(name: &str) -> Result<AnalysisLanguage, WardError> {
    let lower = name.to_lowercase();
    LANGUAGES.into_iter().find(|language| language_name(*language) == lower).ok_or_else(|| {
        let names: Vec<String> = LANGUAGES.iter().map(|language| language_name(*language)).collect();
        WardError(format!("--language must be one of {}; got \"{name}\"", names.join(", ")))
    })
}

pub struct RulesService {
    catalog: Vec<RuleDefinition>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    store: Box<dyn RuleSelectionStore>,
}

impl RulesService {
    pub fn new(catalog: Vec<RuleDefinition>, configurations: Rc<dyn RuleConfigurationFiles>, store: Box<dyn RuleSelectionStore>) -> RulesService {
        RulesService { catalog, configurations, store }
    }

    /// Whether the rule file of check `check` is usable, for `ward doctor`: the number of rules it
    /// selects, or its problems; none when the check reads no rule file.
    pub fn configuration_of(&self, root: &Path, check: &str, rules_file: Option<&str>, listed: bool) -> Option<Result<usize, Vec<String>>> {
        let file = self.configurations.read(root, rules_file)?;
        if listed {
            return Some(Err(vec![super::analysis::listed_with_file(check, file.name())]));
        }
        let set = RuleSet::resolve(&file, &self.catalog, bundled_conflicts());
        Some(if set.problems().is_empty() { Ok(set.rules().len()) } else { Err(set.problems().to_vec()) })
    }

    /// The bundled rules the filter keeps, then the build policy rules.
    ///
    /// # Errors
    /// Fails when `--selected` is set and `ward-rules.toml` has problems.
    pub fn list(&self, root: &Path, filter: &RuleFilter) -> Result<Vec<RuleView>, WardError> {
        let configured = self.configurations.read(root, None);
        let chosen = if filter.selected { Some(self.selected_ids(configured.as_ref())?) } else { None };
        let mut views: Vec<RuleView> = self
            .catalog
            .iter()
            .filter(|rule| filter.preset.is_none_or(|preset| matches_preset(rule, preset)))
            .filter(|rule| filter.language.is_none_or(|language| rule.covers(language)))
            .filter(|rule| filter.category.as_deref().is_none_or(|category| rule.category() == category))
            .filter(|rule| chosen.as_ref().is_none_or(|ids| ids.contains(rule.id())))
            .map(rule_view)
            .collect();
        views.extend(self.build_views(filter, if filter.selected { Some(selected_build_rules(configured.as_ref())?) } else { None }));
        Ok(views)
    }

    fn build_views(&self, filter: &RuleFilter, chosen: Option<BTreeSet<&'static str>>) -> Vec<RuleView> {
        if filter.language.is_some() || filter.category.as_deref().is_some_and(|category| category != BUILD_CATEGORY) {
            return Vec::new();
        }
        BuildRule::ALL
            .into_iter()
            .filter(|rule| filter.preset.is_none_or(|preset| matches_build(*rule, preset)))
            .filter(|rule| chosen.as_ref().is_none_or(|names| names.contains(rule.rule_name())))
            .map(build_view)
            .collect()
    }

    /// # Errors
    /// Fails, with a suggestion when one is close, when no rule has the id.
    pub fn show(&self, id: &str) -> Result<RuleView, WardError> {
        if let Some(rule) = BuildRule::by_id(id) {
            return Ok(build_view(rule));
        }
        self.catalog.iter().find(|rule| rule.id() == id).map(rule_view).ok_or_else(|| WardError(self.unknown(id)))
    }

    /// # Errors
    /// Fails when an id is unknown or the file cannot be edited or written.
    pub fn enable(&self, root: &Path, ids: &[String]) -> Result<(), WardError> {
        self.change(root, ids, rules_edit::enable)
    }

    /// # Errors
    /// As [`RulesService::enable`].
    pub fn disable(&self, root: &Path, ids: &[String]) -> Result<(), WardError> {
        self.change(root, ids, rules_edit::disable)
    }

    fn change(&self, root: &Path, ids: &[String], edit: fn(Option<&str>, &[String]) -> Result<String, String>) -> Result<(), WardError> {
        let unknown: Vec<String> = ids
            .iter()
            .filter(|id| BuildRule::by_id(id).is_none() && self.catalog.iter().all(|rule| rule.id() != id.as_str()))
            .map(|id| self.unknown(id))
            .collect();
        if !unknown.is_empty() {
            return Err(WardError(unknown.join("\n")));
        }
        let text = self.store.read(root)?;
        let edited = edit(text.as_deref(), ids).map_err(|problem| WardError(format!("ward-rules.toml: {problem}")))?;
        self.store.save(root, &edited)?;
        log::debug!("event=rules-edit ids={}", ids.len());
        Ok(())
    }

    fn selected_ids(&self, configured: Option<&RuleConfigFile>) -> Result<BTreeSet<String>, WardError> {
        let table = configured.map_or_else(Select::default, |file| file.select().clone());
        let selection = select(&table, &self.catalog, bundled_conflicts());
        let mut problems: Vec<String> = configured.map(|file| file.problems().to_vec()).unwrap_or_default();
        problems.extend(selection.problems().iter().cloned());
        if problems.is_empty() { Ok(selection.ids().clone()) } else { Err(WardError(problems.join("\n"))) }
    }

    fn unknown(&self, id: &str) -> String {
        let closest = self.catalog.iter().map(RuleDefinition::id).min_by_key(|candidate| distance(id, candidate)).filter(|candidate| distance(id, candidate) <= MAX_DISTANCE);
        match closest {
            Some(candidate) => format!("unknown rule id \"{id}\"; did you mean \"{candidate}\"?"),
            None => format!("unknown rule id \"{id}\""),
        }
    }
}

fn matches_preset(rule: &RuleDefinition, preset: RulePreset) -> bool {
    if preset == RulePreset::None { rule.presets().is_empty() } else { preset.selects(rule) }
}

fn matches_build(rule: BuildRule, preset: RulePreset) -> bool {
    match preset {
        RulePreset::None => !rule.strict(),
        RulePreset::Standard => false,
        _ => rule.strict(),
    }
}

/// The build rules `ward-rules.toml` selects: the strict ones without a file, else its preset, its
/// `include` and its `exclude` (`build.<name>`).
fn selected_build_rules(configured: Option<&RuleConfigFile>) -> Result<BTreeSet<&'static str>, WardError> {
    let Some(file) = configured else {
        return Ok(BuildRule::ALL.into_iter().filter(|rule| rule.strict()).map(BuildRule::rule_name).collect());
    };
    let mut problems: Vec<String> = file.problems().to_vec();
    let select = file.select();
    let preset = select.preset.as_deref().unwrap_or("standard");
    if !["none", "standard", "strict", "agent"].contains(&preset) {
        problems.push(format!("{}: [select] preset: expected one of [none, standard, strict, agent], got \"{preset}\"", file.name()));
    }
    let mut chosen: BTreeSet<&'static str> = BTreeSet::new();
    if preset == "strict" || preset == "agent" {
        chosen.extend(BuildRule::ALL.into_iter().filter(|rule| rule.strict()).map(BuildRule::rule_name));
    }
    let mut named = |key: &str, names: &[String], add: bool| {
        for name in names.iter().filter_map(|name| name.strip_prefix("build.")) {
            match BuildRule::by_name(name) {
                Some(rule) if add => {
                    chosen.insert(rule.rule_name());
                }
                Some(rule) => {
                    chosen.remove(rule.rule_name());
                }
                None => problems.push(format!("{}: [select] {key}: unknown rule \"build.{name}\"", file.name())),
            }
        }
    };
    named("include", &select.include, true);
    named("exclude", &select.exclude, false);
    if problems.is_empty() { Ok(chosen) } else { Err(WardError(problems.join("\n"))) }
}

fn build_view(rule: BuildRule) -> RuleView {
    RuleView {
        id: rule.id(),
        languages: Vec::new(),
        category: BUILD_CATEGORY.to_owned(),
        presets: if rule.strict() { vec![RulePreset::Strict.key().to_owned()] } else { Vec::new() },
        description: rule.description().to_owned(),
        options: rule
            .options()
            .iter()
            .map(|name| OptionView { name: (*name).to_owned(), kind: "string".to_owned(), default: None, min: None, max: None, values: Vec::new() })
            .collect(),
    }
}

fn rule_view(rule: &RuleDefinition) -> RuleView {
    let body: toml::Table = rule.body().parse().unwrap_or_default();
    let mut languages: Vec<String> = rule.languages().iter().map(|language| language_name(*language)).collect();
    languages.sort();
    RuleView {
        id: rule.id().to_owned(),
        languages,
        category: rule.category().to_owned(),
        presets: rule.presets().iter().map(|preset| preset.key().to_owned()).collect(),
        description: description(&body, rule.id()),
        options: rule.options().iter().map(|option| option_view(option, &body)).collect(),
    }
}

/// The body's `description`, or its finding message with the placeholders a run fills in written
/// as words; the id when that leaves no text.
fn description(body: &toml::Table, id: &str) -> String {
    if let Some(text) = body.get("description").and_then(toml::Value::as_str) {
        return text.to_owned();
    }
    let bound = |key| body.get(key).map_or_else(|| "…".to_owned(), default_text);
    let (max, min) = (bound("max"), bound("min"));
    let filled = ["{value}", "{count}", "{kind}", "{type}", "{method}", "{module}", "{directive}", "{previous}", "{name}", "{visibility}"].map(|name| (name, "…"));
    let message = body.get("message").and_then(toml::Value::as_str).unwrap_or(id);
    let words = [("{source}", "a source"), ("{sink}", "a sink"), ("{max}", max.as_str()), ("{min}", min.as_str())];
    let text = words.iter().chain(&filled).fold(message.to_owned(), |text, (from, to)| text.replace(from, to));
    if text == "…" { id.to_owned() } else { text }
}

fn option_view(option: &ward_analysis_engine::domain::rule::RuleOption, body: &toml::Table) -> OptionView {
    let bound = |value: i64| (value != i64::MIN && value != i64::MAX).then_some(value);
    OptionView {
        name: option.name().to_owned(),
        kind: option.kind().key().to_owned(),
        default: body.get(option.parameter()).map(default_text),
        min: bound(option.min()),
        max: bound(option.max()),
        values: option.values().to_vec(),
    }
}

/// A default as the report prints it: a list without brackets, a float as Java writes it.
fn default_text(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Float(number) => format!("{number:?}"),
        toml::Value::Array(items) => items.iter().map(element_text).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

fn element_text(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (i, a) in left.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, b) in right.iter().enumerate() {
            let cost = usize::from(a != *b);
            current.push((current[j] + 1).min(previous[j + 1] + 1).min(previous[j] + cost));
        }
        previous = current;
    }
    previous[right.len()]
}
