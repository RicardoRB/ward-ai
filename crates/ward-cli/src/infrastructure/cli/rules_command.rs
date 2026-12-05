//! `ward rules`: lists and shows the bundled rules and edits `ward-rules.toml`.

use super::args::RulesArgs;
use super::check_command::{Environment, Services};
use super::emit;
use crate::application::rules::{OptionView, RuleFilter, RuleView};
use crate::domain::paths;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const OK: i32 = 0;
const ERROR: i32 = 2;
/// What `show` prints for a rule that no preset selects.
const NO_PRESETS: &str = "none (include only)";

pub fn run(args: &RulesArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = match args {
        RulesArgs::List { directory, preset, language, category, selected, format } => {
            list(env, services, directory.as_deref(), (preset, language, category), *selected, format)
        }
        RulesArgs::Show { id, format } => show(services, id, format),
        RulesArgs::Enable { directory, ids } => edit(env, directory.as_deref(), ids, |root, ids| services.rules.enable(root, ids), "enabled"),
        RulesArgs::Disable { directory, ids } => edit(env, directory.as_deref(), ids, |root, ids| services.rules.disable(root, ids), "disabled"),
    };
    match result {
        Ok(text) => {
            emit(out, &text);
            OK
        }
        Err(message) => {
            emit(err, &format!("ward rules {}: {message}\n", name(args)));
            ERROR
        }
    }
}

fn name(args: &RulesArgs) -> &'static str {
    match args {
        RulesArgs::List { .. } => "list",
        RulesArgs::Show { .. } => "show",
        RulesArgs::Enable { .. } => "enable",
        RulesArgs::Disable { .. } => "disable",
    }
}

fn root(env: &Environment, directory: Option<&Path>) -> PathBuf {
    paths::normalize(&env.directory.join(directory.unwrap_or_else(|| Path::new("."))))
}

fn json_requested(format: &str) -> Result<bool, String> {
    match format {
        "text" => Ok(false),
        "json" => Ok(true),
        _ => Err("--format must be text or json".to_owned()),
    }
}

type Filters<'a> = (&'a Option<String>, &'a Option<String>, &'a Option<String>);

fn list(env: &Environment, services: &Services, directory: Option<&Path>, filters: Filters, selected: bool, format: &str) -> Result<String, String> {
    let as_json = json_requested(format)?;
    let (preset, language, category) = filters;
    let filter = RuleFilter::parse(preset.as_deref(), language.as_deref(), category.as_deref(), selected).map_err(|error| error.0)?;
    let rules = services.rules.list(&root(env, directory), &filter).map_err(|error| error.0)?;
    if as_json {
        let items: Vec<Value> = rules.iter().map(|rule| rule_json(rule, false)).collect();
        return Ok(format!("{}\n", json!({ "rules": items })));
    }
    Ok(rules.iter().map(|rule| format!("{}\t{}\t{}\t{}\t{}\n", rule.id, rule.languages.join(", "), rule.category, rule.presets.join(", "), rule.description)).collect())
}

fn show(services: &Services, id: &str, format: &str) -> Result<String, String> {
    let as_json = json_requested(format)?;
    let rule = services.rules.show(id).map_err(|error| error.0)?;
    if as_json {
        return Ok(format!("{}\n", rule_json(&rule, true)));
    }
    let presets = if rule.presets.is_empty() { NO_PRESETS.to_owned() } else { rule.presets.join(", ") };
    let mut text = format!("{}\n  description: {}\n  languages: {}\n  category: {}\n  presets: {presets}\n", rule.id, rule.description, rule.languages.join(", "), rule.category);
    if !rule.options.is_empty() {
        text.push_str("  options:\n");
        rule.options.iter().for_each(|option| text.push_str(&format!("    {}\n", option_line(option))));
    }
    Ok(text)
}

fn option_line(option: &OptionView) -> String {
    let mut line = format!("{}  {}", option.name, option.kind);
    if let Some(default) = &option.default {
        line.push_str(&format!("  default {default}"));
    }
    if let Some(min) = option.min {
        line.push_str(&format!("  min {min}"));
    }
    if let Some(max) = option.max {
        line.push_str(&format!("  max {max}"));
    }
    if !option.values.is_empty() {
        line.push_str(&format!("  values {}", option.values.join(", ")));
    }
    line
}

fn rule_json(rule: &RuleView, with_options: bool) -> Value {
    let mut object = Map::new();
    object.insert("id".into(), json!(rule.id));
    object.insert("languages".into(), json!(rule.languages));
    object.insert("category".into(), json!(rule.category));
    object.insert("presets".into(), json!(rule.presets));
    object.insert("description".into(), json!(rule.description));
    if with_options {
        object.insert("options".into(), Value::Array(rule.options.iter().map(option_json).collect()));
    }
    Value::Object(object)
}

fn option_json(option: &OptionView) -> Value {
    let mut object = Map::new();
    object.insert("name".into(), json!(option.name));
    object.insert("type".into(), json!(option.kind));
    if let Some(default) = &option.default {
        object.insert("defaultValue".into(), json!(default));
    }
    if let Some(min) = option.min {
        object.insert("min".into(), json!(min));
    }
    if let Some(max) = option.max {
        object.insert("max".into(), json!(max));
    }
    object.insert("values".into(), json!(option.values));
    Value::Object(object)
}

fn edit(
    env: &Environment,
    directory: Option<&Path>,
    ids: &[String],
    apply: impl Fn(&Path, &[String]) -> Result<(), crate::domain::config::WardError>,
    verb: &str,
) -> Result<String, String> {
    apply(&root(env, directory), ids).map_err(|error| error.0)?;
    Ok(format!("{verb} {} in ward-rules.toml\n", ids.join(", ")))
}
