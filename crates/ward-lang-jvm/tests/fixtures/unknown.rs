//! The unknown-type contract: a rule that reads types and finds none reports nothing but its
//! own listed `low` findings.

use crate::fixtures::{Engine, Language, engine, repository, rules};
use crate::rule_fixtures::case_names;
use crate::rule_fixtures_name::unit_name;
use crate::rule_fixtures_unknown::{UnknownTypes, reported_on, run_unknown_type, types_rules, unknown_type_case};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The `Types` rules of a language and the engine that runs them with no type fact.
struct Unknown {
    engine: Engine,
}

impl UnknownTypes for Unknown {
    fn found(&self, rule: &RuleDefinition, directory: &Path) -> Vec<String> {
        let extension = self.engine.extension;
        let present = |stem: &str| {
            let path = directory.join(format!("{stem}.{extension}"));
            path.is_file().then_some(path)
        };
        let (file, suffix) = unknown_type_case(directory, cases(directory, extension), present);
        let text = fs::read_to_string(&file).expect("fixture");
        let unit = SourceUnit::new(unit_name(&file), self.engine.language, &text).expect("unit");
        reported_on(&self.engine.rules, &self.engine.supports, unit, rule, directory, &suffix)
    }
}

/// The cases of a folder: the one with no name when a `violating` file stands for it, then each
/// `violating-<case>` file.
fn cases(directory: &Path, extension: &str) -> Vec<String> {
    let mut found = case_names(directory, &[extension]);
    if directory.join(format!("violating.{extension}")).is_file() {
        found.insert(0, String::new());
    }
    found
}

/// Every `Types` rule of `language` that is not in `source_decided` runs its unknown-type case with no
/// type fact and must report exactly the `line:column:low` lines of `expected-unknown-type.txt`
/// (#1030; no file means nothing: a type it cannot resolve gives no finding). `WARD_UNKNOWN_TYPE_WRITE=1` writes the files from what the rules report now.
pub fn run_unknown_type_of(language: &Language, source_decided: &[&str]) {
    let registry = CheckRegistry::new((language.providers)()).expect("registry");
    let rules: Vec<RuleDefinition> = types_rules(rules(language))
        .into_iter()
        .filter(|rule| !source_decided.contains(&rule.id()))
        .collect();
    run_unknown_type(&Unknown { engine: engine(language, registry) }, &rules, &repository());
}
