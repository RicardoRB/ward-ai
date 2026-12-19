//! The implemented rows: category, presets, fixtures and reference entry of each rule, and the
//! suppression mirrors of the script rules.
use crate::infrastructure::analysis::rule_reference::{Row, catalog, definitions, pages, testdata};
use super::implemented;
use super::opt_in::opt_in_only;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::language::{all as all_languages, key};
use ward_analysis_engine::domain::rule::RuleDefinition;
use crate::infrastructure::analysis::rule_reference::Status;

fn extension(language: AnalysisLanguage) -> &'static str {
    match language {
        AnalysisLanguage::Java => "java",
        AnalysisLanguage::Kotlin => "kt",
        AnalysisLanguage::TypeScript => "ts",
        AnalysisLanguage::JavaScript => "js",
        AnalysisLanguage::Python => "py",
        AnalysisLanguage::Swift => "swift",
        AnalysisLanguage::Rust => "rs",
        AnalysisLanguage::CSharp => "cs",
        AnalysisLanguage::OpenApi => "yaml",
        AnalysisLanguage::Android => "xml",
    }
}

/// Whether `directory` holds the `<base>` source: any extension for a text rule, `.tsx`, `.d.ts` or
/// a Vue component as well as `.ts` for TypeScript, a Vue component as well as `.js` for
/// JavaScript, the language's extension otherwise.
fn has_source(directory: &Path, base: &str, language: Option<AnalysisLanguage>) -> bool {
    match language {
        None => fs::read_dir(directory).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with(&format!("{base}.")))
        }),
        Some(AnalysisLanguage::TypeScript) => ["ts", "tsx", "d.ts", "vue"]
            .iter()
            .any(|ext| directory.join(format!("{base}.{ext}")).is_file()),
        Some(AnalysisLanguage::JavaScript) => ["js", "vue"]
            .iter()
            .any(|ext| directory.join(format!("{base}.{ext}")).is_file()),
        Some(language) => directory.join(format!("{base}.{}", extension(language))).is_file(),
    }
}

/// Whether the fixture directory holds the default violating and passing sources and `expected.txt`.
fn fixtures_complete(directory: &Path, language: Option<AnalysisLanguage>) -> bool {
    has_source(directory, "violating", language)
        && has_source(directory, "passing", language)
        && directory.join("expected.txt").is_file()
}

fn fixture_directory(row: &Row, language: AnalysisLanguage) -> PathBuf {
    let id = row.id_for(language);
    let name = id.rsplit('/').next().unwrap_or(&id);
    testdata().join("rules").join(key(language)).join(name)
}

#[test]
fn every_rule_definition_that_ships_belongs_to_exactly_one_implemented_row() {
    let rows = catalog();
    let mut owners: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for row in rows.iter().filter(|row| !row.breaking()) {
        for id in row.implemented_ids() {
            owners.entry(id).or_default().push(&row.name);
        }
    }
    let definitions = definitions();
    let ids: BTreeSet<&str> = definitions.iter().map(RuleDefinition::id).collect();
    let mut problems: Vec<String> = definitions
        .iter()
        .filter(|rule| owners.get(rule.id()).map_or(0, Vec::len) != 1)
        .map(|rule| format!("{} is in rows {:?}", rule.id(), owners.get(rule.id())))
        .collect();
    problems.extend(
        owners
            .keys()
            .filter(|id| !ids.contains(id.as_str()))
            .map(|id| format!("{id} is implemented without a rule definition")),
    );
    assert!(problems.is_empty(), "{problems:#?}");
}

/// What is wrong with the rule of a `text` row: it is a secret rule in no preset, with fixtures.
fn secret_row_problems(row: &Row, rule: &RuleDefinition) -> Vec<String> {
    let mut problems = Vec::new();
    if rule.category() != "secrets" || !rule.presets().is_empty() {
        problems.push(format!("{} must be of category secrets in no preset", rule.id()));
    }
    if !fixtures_complete(&testdata().join("rules/secrets").join(&row.name), None) {
        problems.push(format!("{} has incomplete fixtures", rule.id()));
    }
    problems
}

/// What is wrong with the rule an implemented row has for `language`.
fn rule_problems(row: &Row, language: AnalysisLanguage, rule: &RuleDefinition, opt_in_only: &BTreeSet<String>, reference: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if rule.category().trim().is_empty() {
        problems.push(format!("{} has no category", rule.id()));
    }
    if !row.category.is_empty() && row.category != rule.category() {
        problems.push(format!("row {} has category {}, its rule {}", row.name, row.category, rule.category()));
    }
    if !opt_in_only.contains(rule.id()) && rule.presets().is_empty() {
        problems.push(format!("{} is in no preset", rule.id()));
    }
    if !fixtures_complete(&fixture_directory(row, language), Some(language)) {
        problems.push(format!("{} has incomplete fixtures", rule.id()));
    }
    if !reference.contains(&format!("`{}`", rule.id())) {
        problems.push(format!("{} has no reference entry", rule.id()));
    }
    problems
}

#[test]
fn every_implemented_pair_has_a_category_presets_fixtures_and_a_reference_entry() {
    let rows = catalog();
    let definitions = definitions();
    let reference: String = pages(&rows, &definitions).into_iter().map(|(_, text)| text).collect();
    let by_id: BTreeMap<&str, &RuleDefinition> =
        definitions.iter().map(|rule| (rule.id(), rule)).collect();
    let opt_in_only = opt_in_only();
    let mut problems = Vec::new();
    for row in rows.iter().filter(|row| !row.breaking()) {
        if row.text.is_some() {
            problems.extend(secret_row_problems(row, by_id[row.text_id().as_str()]));
        }
        for language in row.languages(implemented) {
            problems.extend(rule_problems(row, language, by_id[row.id_for(language).as_str()], &opt_in_only, &reference));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_eslint_counterpart_of_an_implemented_script_rule_is_honored_for_project_suppressions() {
    use crate::domain::project_suppression::eslint_mirrors;
    let mut problems = Vec::new();
    for row in catalog() {
        let eslint_rules = ["eslint", "typescript-eslint"].into_iter().filter_map(|tool| row.counterparts.get(tool)).flatten();
        for eslint in eslint_rules {
            for language in [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript] {
                if matches!(row.status(language), Status::Implemented) && !eslint_mirrors(eslint, &row.id_for(language)) {
                    problems.push(format!("{eslint} is not mirrored by {}: add it to RENAMED of project_suppression.rs", row.id_for(language)));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_catalog_covers_every_engine_language_somewhere() {
    let rows = catalog();
    for language in all_languages() {
        assert!(
            rows.iter().any(|row| implemented(row.status(language))),
            "no implemented rule in {}",
            key(language)
        );
    }
}
