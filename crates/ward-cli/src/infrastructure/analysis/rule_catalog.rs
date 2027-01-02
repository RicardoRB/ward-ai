//! Every bundled rule, of every language, for the commands that list and edit rules. Only the
//! `ward` gate runs rules, and only the Python ones.

use super::rule_files_bundled::{
    ANDROID_RULE_FILES, CSHARP_RULE_FILES, JVM_RULE_FILES, NODE_RULE_FILES, OPENAPI_RULE_FILES, PYTHON_RULE_FILES,
    RUST_RULE_FILES, SECRET_RULE_FILES, SWIFT_RULE_FILES,
};
use std::collections::BTreeSet;
use ward_analysis_engine::application::rule::{claim_ids, RuleFile};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// Every rule of `files` in file order, and a message for each file that cannot be used.
pub fn load(files: &[(&str, &str)]) -> (Vec<RuleDefinition>, Vec<String>) {
    let mut rules: Vec<RuleDefinition> = Vec::new();
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for (name, text) in files {
        match RuleFile::read(name, text).and_then(|file| claim_ids(&mut ids, &file).map(|()| file)) {
            Ok(file) => rules.extend(file),
            Err(error) => errors.push(error.to_string()),
        }
    }
    (rules, errors)
}

/// The rule files of all modules, sorted by resource name as the 0.12.x classpath source sorts them.
fn all_files() -> Vec<(&'static str, &'static str)> {
    let lists = [
        JVM_RULE_FILES,
        NODE_RULE_FILES,
        PYTHON_RULE_FILES,
        SWIFT_RULE_FILES,
        RUST_RULE_FILES,
        CSHARP_RULE_FILES,
        SECRET_RULE_FILES,
        OPENAPI_RULE_FILES,
        ANDROID_RULE_FILES,
    ];
    let mut files: Vec<(&str, &str)> = lists.iter().flat_map(|list| list.iter().copied()).collect();
    files.sort_by_key(|(name, _)| *name);
    files
}

/// The catalog of every bundled rule and the files that could not be read.
pub fn bundled_catalog() -> (Vec<RuleDefinition>, Vec<String>) {
    load(&all_files())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_that_repeats_an_id_of_an_earlier_file_adds_none_of_its_rules() {
        let rule = |id: &str| format!("[[rules]]\nid = \"{id}\"\nlanguage = \"rust\"\ncapability = \"SYNTAX\"\nseverity = \"warning\"\ncategory = \"style\"\nbody = '''\ncheck = \"forbidden-node\"\n'''\n");
        let (first, second, third) = (rule("ward:rust/one"), rule("ward:rust/two") + &rule("ward:rust/one"), rule("ward:rust/two"));
        let (rules, errors) = super::load(&[("1.toml", &first), ("2.toml", &second), ("3.toml", &third)]);
        assert_eq!(errors, ["Analysis rule id 'ward:rust/one' is defined more than once. Each rule needs its own id."]);
        assert_eq!(rules.iter().map(|rule| rule.id()).collect::<Vec<_>>(), ["ward:rust/one", "ward:rust/two"]);
    }

    use super::*;
    use std::path::Path;

    /// The `.toml` files under `rules/` of a crate's resources, sorted, without the modifier tables
    /// and the secret allowlist, which are not rule files.
    fn rule_files_of(resources: &str) -> Vec<String> {
        let root = Path::new("../..").join(resources);
        let mut names = Vec::new();
        let mut folders = vec![root.join("rules")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("rule folder") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "toml") {
                    let name = path.strip_prefix(&root).expect("inside").to_string_lossy().replace('\\', "/");
                    names.push(name);
                }
            }
        }
        names.retain(|name| !name.starts_with("rules/modifiers/") && name != "rules/secrets/secrets-allowlist.toml");
        names.sort();
        names
    }

    #[test]
    fn every_list_holds_the_rule_files_of_its_folder() {
        let modules = [
            ("crates/ward-lang-jvm/resources", JVM_RULE_FILES),
            ("crates/ward-lang-node/resources", NODE_RULE_FILES),
            ("crates/ward-lang-python/resources", PYTHON_RULE_FILES),
            ("crates/ward-lang-swift/resources", SWIFT_RULE_FILES),
            ("crates/ward-lang-rust/resources", RUST_RULE_FILES),
            ("crates/ward-lang-csharp/resources", CSHARP_RULE_FILES),
            ("crates/ward-lang-openapi/resources", OPENAPI_RULE_FILES),
            ("crates/ward-lang-android/resources", ANDROID_RULE_FILES),
            ("crates/ward-cli/resources", SECRET_RULE_FILES),
        ];
        for (folder, embedded) in modules {
            let names: Vec<&str> = embedded.iter().map(|(name, _)| *name).collect();
            assert_eq!(names, rule_files_of(folder), "{folder}");
        }
    }

    /// The most rules a rule file holds, so that the name of a file says where a rule is. A file
    /// that would hold more is divided by subject.
    const RULES_PER_FILE: usize = 49;

    /// Only the rule files of the language crates: the secret rules of `ward-cli` are generated
    /// data in one file that is not edited by hand.
    #[test]
    fn no_rule_file_of_a_language_holds_more_rules_than_the_limit() {
        let crates = ["jvm", "node", "python", "swift", "rust", "csharp", "openapi", "android"];
        let mut too_large = Vec::new();
        for folder in crates.map(|name| format!("crates/ward-lang-{name}/resources")) {
            for name in rule_files_of(&folder) {
                let path = Path::new("../..").join(&folder).join(&name);
                let text = std::fs::read_to_string(&path).expect("rule file");
                let rules = RuleFile::read(&name, &text).unwrap_or_else(|error| panic!("{error}")).into_iter().count();
                if rules > RULES_PER_FILE {
                    too_large.push(format!("{folder}/{name} holds {rules} rules"));
                }
            }
        }
        assert!(too_large.is_empty(), "a rule file holds at most {RULES_PER_FILE} rules; divide it by subject: {too_large:#?}");
    }

    #[test]
    fn every_bundled_file_is_read_without_error() {
        let (rules, errors) = bundled_catalog();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(rules.len() > 3000);
    }
}
