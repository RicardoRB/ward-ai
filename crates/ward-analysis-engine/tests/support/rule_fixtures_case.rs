//! One case of a rule's fixtures: the `violating` file reports exactly the positions of
//! `expected.txt` and the `passing` file reports nothing. A fixture test includes this file with
//! `#[path]` at the root of its crate, as `rule_fixtures_case`, and implements `CaseRunner`.

use crate::rule_fixtures::{case_names, case_suffix, configured, expected};
use std::path::{Path, PathBuf};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// How a language reads the fixtures of a case.
pub trait CaseRunner {
    /// The extensions a fixture of the language may have, without the dot.
    fn extensions(&self) -> &[&str];

    /// The `line:column` of each finding of `rule` on `file`, or why the rule did not run.
    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String>;

    /// The fixture `<stem>.<extension>` of a folder, whichever extension it has.
    fn fixture(&self, directory: &Path, stem: &str) -> Option<PathBuf> {
        self.extensions()
            .iter()
            .map(|extension| directory.join(format!("{stem}.{extension}")))
            .find(|path| path.is_file())
    }

    /// The cases of a folder: the one with no name when a `violating` file stands for it, then
    /// each `violating-<case>` or `passing-<case>` file.
    fn cases(&self, directory: &Path) -> Vec<String> {
        let mut found = case_names(directory, self.extensions());
        if self.fixture(directory, "violating").is_some() {
            found.insert(0, String::new());
        }
        found
    }

    /// What else a violating case must satisfy once its positions match; `None` when nothing differs.
    fn further_difference(&self, _rule: &RuleDefinition, _directory: &Path, _suffix: &str, _violating: &Path) -> Option<String> {
        None
    }
}

/// `None` when the case passes, else what differed. A named case may have only its `passing` file.
pub fn run_case(runner: &impl CaseRunner, rule: &RuleDefinition, directory: &Path, case: &str) -> Option<String> {
    let suffix = case_suffix(case);
    let configured = configured(rule, directory, &suffix);
    if let Some(violating) = runner.fixture(directory, &format!("violating{suffix}")) {
        match runner.positions(&configured, &violating) {
            Err(reason) => return Some(reason),
            Ok(found) if found != expected(directory, &suffix) => {
                return Some(format!("violating{suffix}: {found:?} != {:?}", expected(directory, &suffix)));
            }
            Ok(_) => {}
        }
        if let Some(difference) = runner.further_difference(&configured, directory, &suffix, &violating) {
            return Some(difference);
        }
    }
    let passing = runner.fixture(directory, &format!("passing{suffix}"))?;
    match runner.positions(&configured, &passing) {
        Ok(found) if found.is_empty() => None,
        Ok(found) => Some(format!("passing{suffix}: {found:?}")),
        Err(reason) => Some(reason),
    }
}
