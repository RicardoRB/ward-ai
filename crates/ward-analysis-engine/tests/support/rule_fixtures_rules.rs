//! The bundled rule files of a language, read as the fixture tests need them. A fixture test
//! includes this file with `#[path]` at the root of its crate, as `rule_fixtures_rules`.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_engine::application::rule::RuleFile;
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The paths of the rule files `names` under the `resources` folder of a language crate.
pub fn rule_paths<'a>(resources: &Path, names: impl Iterator<Item = &'a str>) -> Vec<PathBuf> {
    names.map(|name| resources.join(name)).collect()
}

/// The rules of the rule files at `files`.
pub fn read_rules(files: &[PathBuf]) -> Vec<RuleDefinition> {
    files
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .collect()
}
