//! Every bundled rule, of every language, for the commands that list and edit rules. Only the
//! `ward` gate runs rules, and only the Python ones.

use super::rule_files_bundled::{
    ANDROID_RULE_FILES, CSHARP_RULE_FILES, JVM_RULE_FILES, NODE_RULE_FILES, OPENAPI_RULE_FILES, PYTHON_RULE_FILES,
    RUST_RULE_FILES, SECRET_RULE_FILES, SWIFT_RULE_FILES,
};
use ward_analysis_engine::application::rule::{require_unique, RuleFile};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// Every rule of `files` in file order, and a message for each file that cannot be used.
pub fn load(files: &[(&str, &str)]) -> (Vec<RuleDefinition>, Vec<String>) {
    let mut rules: Vec<RuleDefinition> = Vec::new();
    let mut errors = Vec::new();
    for (name, text) in files {
        match RuleFile::read(name, text).and_then(|file| require_unique(&rules, &file).map(|()| file)) {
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
    use super::*;
    use std::path::Path;

    fn java_list(path: &str) -> Vec<String> {
        let text = std::fs::read_to_string(Path::new("../..").join(path)).expect("list");
        let mut names = Vec::new();
        for part in text.split('"').skip(1).step_by(2) {
            if part.ends_with(".toml") {
                names.push(part.to_owned());
            }
        }
        names
    }

    #[test]
    fn every_list_is_the_one_of_its_java_module() {
        let modules = [
            ("ward-lang-jvm/src/main/java/dev/ward/analysis/application/jvm/JvmRuleFiles.java", JVM_RULE_FILES),
            ("ward-lang-node/src/main/java/dev/ward/analysis/application/node/NodeRuleFiles.java", NODE_RULE_FILES),
            ("ward-lang-python/src/main/java/dev/ward/analysis/application/python/PythonRuleFiles.java", PYTHON_RULE_FILES),
            ("ward-lang-swift/src/main/java/dev/ward/analysis/application/swift/SwiftRuleFiles.java", SWIFT_RULE_FILES),
            ("ward-lang-rust/src/main/java/dev/ward/analysis/application/rust/RustRuleFiles.java", RUST_RULE_FILES),
            ("ward-lang-csharp/src/main/java/dev/ward/analysis/application/csharp/CSharpRuleFiles.java", CSHARP_RULE_FILES),
            ("ward-lang-openapi/src/main/java/dev/ward/analysis/application/openapi/OpenApiRuleFiles.java", OPENAPI_RULE_FILES),
            ("ward-lang-android/src/main/java/dev/ward/analysis/application/android/AndroidRuleFiles.java", ANDROID_RULE_FILES),
            ("ward-cli/src/main/java/dev/ward/infrastructure/rule/SecretRuleFiles.java", SECRET_RULE_FILES),
        ];
        for (path, embedded) in modules {
            let names: Vec<&str> = embedded.iter().map(|(name, _)| *name).collect();
            assert_eq!(names, java_list(path), "{path}");
        }
    }

    #[test]
    fn every_bundled_file_is_read_without_error() {
        let (rules, errors) = bundled_catalog();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(rules.len() > 3000);
    }
}
