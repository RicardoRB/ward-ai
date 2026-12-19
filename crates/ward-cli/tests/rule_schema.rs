//! The JSON Schema of `ward-rules.toml` is published with the website and committed, so an editor
//! always has it: each shipped rule is a property of its group under `rules`, whose object lists
//! the rule's options with their declared types, bounds and enum values, plus `severity` and
//! `exclude-paths`. The committed file must match the bundled catalog; regenerate it with
//! `WARD_RULES_SCHEMA_WRITE=1 cargo test -p ward-cli --test rule_schema`.
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity};
use ward_analysis_engine::domain::language;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RuleOption, RuleOptionType, RulePreset};
use ward_cli::infrastructure::analysis::bundled_catalog;

const COMMITTED: &str = "../../website/public/schemas/ward-rules.schema.json";
const PREFIX: &str = "ward:";

fn string_array(items: Value) -> Value {
    json!({"type": "array", "items": items})
}

fn enumeration(values: Vec<String>) -> Value {
    json!({"type": "string", "enum": values})
}

fn option(option: &RuleOption) -> Value {
    match option.kind() {
        RuleOptionType::Integer => {
            let mut schema = Map::new();
            schema.insert("type".into(), json!("integer"));
            if option.min() != i64::MIN {
                schema.insert("minimum".into(), json!(option.min()));
            }
            if option.max() != i64::MAX {
                schema.insert("maximum".into(), json!(option.max()));
            }
            Value::Object(schema)
        }
        RuleOptionType::Boolean => json!({"type": "boolean"}),
        RuleOptionType::StringList => string_array(json!({"type": "string"})),
        RuleOptionType::TableList => json!({"type": "array", "items": {"type": "object", "additionalProperties": {"anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}}}),
        RuleOptionType::Enum => enumeration(option.values().to_vec()),
        RuleOptionType::Regex => json!({"type": "string", "description": "A regular expression."}),
        // 0.12.x wrote a number option as a string too.
        RuleOptionType::String | RuleOptionType::Number => json!({"type": "string"}),
    }
}

fn rule(definition: &RuleDefinition) -> Value {
    let mut properties = Map::new();
    properties.insert("severity".into(), enumeration(vec!["error".into(), "warning".into()]));
    properties.insert("exclude-paths".into(), string_array(json!({"type": "string"})));
    for declared in definition.options() {
        properties.insert(declared.name().to_owned(), option(declared));
    }
    json!({"type": "object", "additionalProperties": false, "properties": properties})
}

fn select(definitions: &[RuleDefinition]) -> Value {
    let presets: Vec<&str> = RulePreset::all().iter().map(|preset| preset.key()).collect();
    let languages: Vec<&str> = language::all().into_iter().map(language::key).collect();
    let categories: BTreeSet<&str> = definitions.iter().map(RuleDefinition::category).filter(|category| !category.is_empty()).collect();
    let ids: BTreeSet<String> = definitions.iter().map(|definition| definition.id()[PREFIX.len()..].replace('/', ".")).collect();
    let ids: Vec<String> = ids.into_iter().collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "preset": {"type": "string", "enum": presets},
            "preset-version": {"type": "string", "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+$", "description": "The Ward release whose preset rules are kept, from 0.14.0 to the running release; rules that entered the preset later are not selected."},
            "languages": string_array(json!({"type": "string", "enum": languages})),
            "categories": string_array(json!({"type": "string", "enum": categories})),
            "include": string_array(enumeration(ids.clone())),
            "exclude": string_array(enumeration(ids)),
        }
    })
}

/// The schema text of `definitions`, ending with a line break, as 0.12.x `RuleSchema` wrote it.
fn render(definitions: &[RuleDefinition]) -> String {
    let by_id: BTreeMap<&str, &RuleDefinition> = definitions.iter().map(|definition| (definition.id(), definition)).collect();
    let mut defs = Map::new();
    let mut groups: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
    for (id, definition) in &by_id {
        defs.insert((*id).to_owned(), rule(definition));
        let (group, name) = id[PREFIX.len()..].split_once('/').expect("ward:<group>/<name>");
        let reference = json!({"$ref": format!("#/$defs/{}", id.replace('/', "~1"))});
        groups.entry(group).or_default().insert(name.to_owned(), reference);
    }
    let mut rules = Map::new();
    for (group, members) in groups {
        rules.insert(group.to_owned(), json!({"type": "object", "additionalProperties": false, "properties": members}));
    }
    let root = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "ward-rules.toml",
        "description": "Rule selection, rule options, severity and excluded paths of the ward gate. Generated from the rule catalog by RuleSchemaTest; do not edit by hand.",
        "type": "object",
        "additionalProperties": false,
        "$defs": defs,
        "properties": {
            "version": {"const": 1},
            "select": select(definitions),
            "exclude": {"type": "object", "additionalProperties": false, "properties": {"paths": string_array(json!({"type": "string"}))}},
            "target-version": target_versions(),
            "rules": {"type": "object", "additionalProperties": false, "properties": rules},
        }
    });
    serde_json::to_string_pretty(&root).expect("json") + "\n"
}

/// `[target-version]`: the language version the project targets, per language.
fn target_versions() -> Value {
    let version = json!({"type": ["string", "integer"], "description": "A version such as \"3.9\" or 17."});
    let languages = ["java", "kotlin", "typescript", "javascript", "python", "swift", "rust", "csharp"];
    let properties: Map<String, Value> = languages.iter().map(|language| ((*language).to_owned(), version.clone())).collect();
    json!({"type": "object", "additionalProperties": false, "description": "The language version the project targets, which replaces the one read from the build files.", "properties": properties})
}

fn shipped() -> Vec<RuleDefinition> {
    let (rules, errors) = bundled_catalog();
    assert!(errors.is_empty(), "{errors:?}");
    rules
}

#[test]
fn the_committed_schema_matches_the_rule_catalog() {
    let generated = render(&shipped());
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join(COMMITTED);
    if std::env::var("WARD_RULES_SCHEMA_WRITE").is_ok_and(|value| value == "1") {
        std::fs::write(&committed, &generated).expect("write the schema");
    }
    let text = std::fs::read_to_string(&committed).expect("the committed schema");
    assert!(text == generated, "the committed schema is stale; regenerate it with WARD_RULES_SCHEMA_WRITE=1");
}

#[test]
fn the_schema_lists_every_shipped_rule_id() {
    let rules = shipped();
    let generated = render(&rules);
    let missing: Vec<&str> = rules.iter().map(RuleDefinition::id).filter(|id| !generated.contains(&format!("\"{id}\": {{"))).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

fn sizes() -> RuleDefinition {
    let options = [
        RuleOption::declared("max", RuleOptionType::Integer, None, (1, 500), Vec::new()).expect("max"),
        RuleOption::declared("mode", RuleOptionType::Enum, None, (i64::MIN, i64::MAX), vec!["a".into(), "say \"hi\" \\ twice".into()]).expect("mode"),
        RuleOption::new("flag", RuleOptionType::Boolean),
        RuleOption::new("names", RuleOptionType::StringList),
        RuleOption::new("pattern", RuleOptionType::Regex),
        RuleOption::new("label", RuleOptionType::String),
    ];
    RuleDefinition::new("ward:java/method-length", [AnalysisLanguage::Java], RuleCapability::Syntax, AnalysisSeverity::Warning, "")
        .expect("rule")
        .with_metadata("sizes", [RulePreset::Standard], options)
}

fn naming() -> RuleDefinition {
    RuleDefinition::new("ward:typescript/function-name", [AnalysisLanguage::TypeScript], RuleCapability::Symbols, AnalysisSeverity::Error, "")
        .expect("rule")
        .with_metadata("naming", [], [])
}

#[test]
fn a_rule_lists_its_options_with_their_declared_types_bounds_and_escaped_enum_values() {
    let schema = render(&[sizes()]);
    assert_eq!(schema.matches("\"ward:java/method-length\": {").count(), 1);
    for expected in [
        "\"max\": {\n",
        "\"minimum\": 1",
        "\"maximum\": 500",
        "\"type\": \"boolean\"",
        "\"type\": \"array\"",
        "\"description\": \"A regular expression.\"",
        "\"a\",\n",
        "\"say \\\"hi\\\" \\\\ twice\"\n",
        "\"severity\": {",
        "\"error\",\n",
        "\"warning\"\n",
        "\"exclude-paths\": {",
        "\"additionalProperties\": false",
        "\"version\": {\n",
        "\"exclude\": {",
        "\"target-version\": {",
        "\"const\": 1",
        "\"$ref\": \"#/$defs/ward:java~1method-length\"",
    ] {
        assert!(schema.contains(expected), "{expected}");
    }
    assert!(schema.starts_with("{\n") && schema.ends_with("}\n"));
}

#[test]
fn select_lists_presets_languages_categories_and_rule_ids_whatever_the_order_of_the_rules() {
    let schema = render(&[sizes(), naming()]);
    for expected in ["\"none\"", "\"agent\"", "\"csharp\"", "\"openapi\"", "\"naming\"", "\"sizes\"", "\"typescript.function-name\""] {
        assert!(schema.contains(expected), "{expected}");
    }
    assert_eq!(schema, render(&[naming(), sizes()]));
}
