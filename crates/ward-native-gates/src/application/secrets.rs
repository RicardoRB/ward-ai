//! The `secrets` gate: runs the secret rules over the text files of a project.

use crate::domain::gate::{Finding, GateOutcome, Severity};
use ward_analysis_engine::domain::regex::JavaRegex;
use super::secrets_history::{History, HistoryFindings};
use crate::domain::secrets::cache::{self, ResultCache};
use crate::domain::secrets::{exclude_glob, OVER_BUDGET, Allowlist, SecretMatch, SecretRule, TextFile};

const TOOL: &str = "secrets";

/// The text files a gate scans, read by an adapter.
pub struct ScanInput {
    pub files: Vec<TextFile>,
    pub errors: Vec<String>,
    pub too_large: Vec<String>,
}

pub struct SecretsGate<'a> {
    pub name: String,
    pub rules: &'a [SecretRule],
    pub global: &'a [Allowlist],
    /// Results of the files already scanned, when there is a place to keep them.
    pub cache: Option<&'a dyn ResultCache>,
    /// The history to scan too, when it is asked for.
    pub history: Option<History<'a>>,
    /// The root of the project, where the history is read.
    pub root: std::path::PathBuf,
    /// By rule id, the patterns of the paths that rule leaves out in `ward-rules.toml`.
    pub rule_excludes: &'a [(String, Vec<JavaRegex>)],
}

/// The hits of one file and the rules the regex engine gave up on.
struct FileRun {
    hits: Vec<(String, SecretMatch)>,
    over_budget: Vec<String>,
}

impl SecretsGate<'_> {
    /// The globs of `exclude-paths` as matchers, or the problems of the invalid ones.
    ///
    /// # Errors
    /// Fails with one message per invalid glob.
    pub fn excludes(name: &str, globs: &[String]) -> Result<Vec<regex::Regex>, Vec<String>> {
        let (valid, invalid): (Vec<_>, Vec<_>) = globs.iter().map(|glob| exclude_glob(glob).map_err(|_| format!("ward.toml: [checks.{name}] exclude-paths: invalid glob \"{glob}\""))).partition(Result::is_ok);
        if invalid.is_empty() { Ok(valid.into_iter().flatten().collect()) } else { Err(invalid.into_iter().filter_map(Result::err).collect()) }
    }

    /// The outcome over `input`: an unreadable file is an execution error, never a pass; a file too
    /// large to scan is a warning that names it.
    pub fn execute(&self, input: &ScanInput) -> GateOutcome {
        if !input.errors.is_empty() {
            return GateOutcome::execution_error(&self.name, &input.errors.join("; "));
        }
        let (mut findings, over_budget) = self.findings(&input.files);
        let past = match self.history.as_ref().map(|history| history.scan(&self.root, self.rules, self.global)) {
            Some(Err(message)) => return GateOutcome::execution_error(&self.name, &message),
            Some(Ok(found)) => found,
            None => HistoryFindings::default(),
        };
        findings.extend(past.hits.iter().map(|hit| self.finding(&hit.rule, self.severity_of(&hit.rule), &format!("{} in commit {}", hit.message, hit.commit), Some(&hit.path), (hit.line, hit.column))));
        findings.retain(|found| !self.excluded(found));
        findings.sort_by(|left, right| (&left.file, left.line, left.column, &left.rule).cmp(&(&right.file, right.line, right.column, &right.rule)));
        let skipped = input.too_large.len() + over_budget.len() + past.gave_up.len();
        findings.extend(input.too_large.iter().map(|path| self.finding("not-scanned", Severity::Warning, "the file is larger than 8 MiB, so it was not scanned", Some(path), (0, 0))));
        findings.extend(over_budget.iter().map(|(path, rule)| self.finding("not-scanned", Severity::Warning, &format!("{rule}: {OVER_BUDGET}"), Some(path), (0, 0))));
        findings.extend(past.gave_up.iter().map(|gave| self.finding("not-scanned", Severity::Warning, &format!("{}: {OVER_BUDGET} in commit {}", gave.rule, gave.commit), Some(&gave.path), (0, 0))));
        log::debug!("event=secrets-run files={} rules={} findings={}", input.files.len(), self.rules.len(), findings.len());
        let reported = findings.iter().filter(|found| found.rule != "not-scanned").count();
        let mut outcome = GateOutcome::of_findings(&self.name, &format!("{} rule(s)", self.rules.len()), findings);
        outcome.summary = format!("{} rule(s), {reported} finding(s)", self.rules.len());
        if skipped > 0 {
            outcome.summary = format!("{}, {skipped} not scanned", outcome.summary);
        }
        outcome
    }

    /// The findings in report order, and the (file, rule) pairs the engine gave up on.
    fn findings(&self, files: &[TextFile]) -> (Vec<Finding>, Vec<(String, String)>) {
        let set = cache::rule_set_digest(self.rules, self.global);
        let mut found = Vec::new();
        let mut gave_up = Vec::new();
        for file in files {
            let run = self.file(file, &set);
            gave_up.extend(run.over_budget.into_iter().map(|rule| (file.path.clone(), rule)));
            found.extend(run.hits.into_iter().map(|(rule, hit)| (file, rule, hit)));
        }
        let mut found: Vec<Finding> = found.into_iter().map(|(file, rule, hit)| self.hit(file, &rule, hit)).collect();
        found.sort_by(|left, right| (&left.file, left.line, left.column, &left.rule).cmp(&(&right.file, right.line, right.column, &right.rule)));
        (found, gave_up)
    }

    /// The stored result of `file` when there is one; otherwise every rule runs, and the result is
    /// stored when none of them gave up.
    fn file(&self, file: &TextFile, set: &str) -> FileRun {
        let key = cache::file_key(set, file);
        if let Some(hits) = self.cache.and_then(|cache| cache.read(&key)).and_then(|text| cache::decode(&text)) {
            return FileRun { hits, over_budget: Vec::new() };
        }
        let mut run = FileRun { hits: Vec::new(), over_budget: Vec::new() };
        for rule in self.rules {
            let result = rule.run(file, self.global);
            if result.over_budget {
                run.over_budget.push(rule.id.clone());
            }
            run.hits.extend(result.matches.into_iter().map(|hit| (rule.id.clone(), hit)));
        }
        if let (Some(cache), true) = (self.cache, run.over_budget.is_empty()) {
            cache.write(&key, &cache::encode(&run.hits));
        }
        run
    }

    fn hit(&self, file: &TextFile, rule: &str, hit: SecretMatch) -> Finding {
        let message = self.rules.iter().find(|candidate| candidate.id == rule).map_or("", |candidate| candidate.message.as_str());
        self.finding(rule, self.severity_of(rule), message, Some(&file.path), (hit.line, hit.column))
    }

    fn severity_of(&self, rule: &str) -> Severity {
        self.rules.iter().find(|candidate| candidate.id == rule).map_or(Severity::Error, |candidate| candidate.severity)
    }

    /// Whether `ward-rules.toml` leaves the finding's path out for its rule.
    fn excluded(&self, found: &Finding) -> bool {
        let Some(path) = found.file.as_deref() else { return false };
        self.rule_excludes.iter().any(|(id, patterns)| *id == found.rule && patterns.iter().any(|pattern| pattern.is_whole_match(path)))
    }

    fn finding(&self, rule: &str, severity: Severity, message: &str, file: Option<&String>, at: (u32, u32)) -> Finding {
        let located = |value: u32| (value > 0).then_some(value);
        Finding { gate: self.name.clone(), tool: TOOL.to_owned(), rule: rule.to_owned(), severity, message: message.to_owned(), file: file.cloned(), line: located(at.0), column: located(at.1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::Status;
    use crate::domain::secrets::SecretRule;
    use ward_analysis_engine::domain::regex::JavaRegex;

    fn gate_rules() -> Vec<SecretRule> {
        vec![SecretRule {
            id: "ward:secrets/t".to_owned(),
            regex: JavaRegex::new("TOKEN-[0-9]{4}").ok(),
            path: None,
            keywords: vec!["token".to_owned()],
            entropy: None,
            secret_group: 0,
            multiline: false,
            allowlists: Vec::new(),
            message: "found".to_owned(),
            severity: Severity::Error,
        }]
    }

    fn input(files: &[(&str, &str)]) -> ScanInput {
        ScanInput { files: files.iter().map(|(path, text)| TextFile { path: (*path).to_owned(), text: (*text).to_owned() }).collect(), errors: Vec::new(), too_large: Vec::new() }
    }

    #[test]
    fn a_rule_leaves_out_the_paths_ward_rules_names_and_its_severity_is_kept() {
        let mut rules = gate_rules();
        rules[0].severity = Severity::Warning;
        let excludes = vec![("ward:secrets/t".to_owned(), vec![JavaRegex::new("gen/.*").unwrap()])];
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[], cache: None, history: None, root: std::path::PathBuf::new(), rule_excludes: &excludes };
        let outcome = gate.execute(&input(&[("gen/a.txt", "TOKEN-0000"), ("src/b.txt", "TOKEN-1111")]));
        assert_eq!(outcome.findings.iter().map(|f| (f.file.clone().unwrap(), f.severity)).collect::<Vec<_>>(), [("src/b.txt".to_owned(), Severity::Warning)]);
    }

    #[test]
    fn findings_name_file_line_and_column_in_report_order() {
        let rules = gate_rules();
        let gate = SecretsGate { name: "secrets".to_owned(), rules: &rules, global: &[], cache: None, history: None, root: std::path::PathBuf::new(), rule_excludes: &[] };
        let outcome = gate.execute(&input(&[("b.txt", "x\n  TOKEN-1234"), ("a.txt", "TOKEN-0000"), ("c.txt", "clean")]));
        assert_eq!((outcome.status, outcome.errors), (Status::Failed, 2));
        let places: Vec<(Option<String>, Option<u32>, Option<u32>)> = outcome.findings.iter().map(|f| (f.file.clone(), f.line, f.column)).collect();
        assert_eq!(places, [(Some("a.txt".to_owned()), Some(1), Some(1)), (Some("b.txt".to_owned()), Some(2), Some(3))]);
        assert_eq!(outcome.findings[0].rule, "ward:secrets/t");
    }

    #[test]
    fn an_unreadable_file_is_an_execution_error_and_a_large_one_a_warning() {
        let rules = gate_rules();
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[], cache: None, history: None, root: std::path::PathBuf::new(), rule_excludes: &[] };
        let broken = ScanInput { errors: vec!["x: the file could not be read".to_owned()], ..input(&[]) };
        assert_eq!(gate.execute(&broken).status, Status::ExecutionError);
        let large = ScanInput { too_large: vec!["big.bin".to_owned()], ..input(&[("a", "")]) };
        let outcome = gate.execute(&large);
        assert_eq!((outcome.status, outcome.warnings), (Status::Passed, 1));
        assert_eq!(outcome.summary, "1 rule(s), 0 finding(s), 1 not scanned");
        assert_eq!(outcome.findings[0].line, None);
    }

    #[test]
    fn invalid_globs_are_reported_by_name() {
        assert_eq!(SecretsGate::excludes("secrets", &["a/**".to_owned()]).map(|found| found.len()), Ok(1));
        let problems = SecretsGate::excludes("secrets", &["[x]".to_owned(), "{".to_owned()]).unwrap_err();
        assert_eq!(problems.len(), 2);
        assert!(problems[0].contains("[checks.secrets] exclude-paths: invalid glob \"[x]\""));
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    use crate::domain::gate::Status;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use ward_analysis_engine::domain::regex::JavaRegex;

    #[derive(Default)]
    struct Memory(RefCell<HashMap<String, String>>);

    impl ResultCache for Memory {
        fn read(&self, key: &str) -> Option<String> {
            self.0.borrow().get(key).cloned()
        }
        fn write(&self, key: &str, value: &str) {
            self.0.borrow_mut().insert(key.to_owned(), value.to_owned());
        }
    }

    fn rule(pattern: &str) -> SecretRule {
        SecretRule { id: "ward:secrets/t".to_owned(), regex: JavaRegex::new(pattern).ok(), path: None, keywords: Vec::new(), entropy: None, secret_group: 0, multiline: false, allowlists: Vec::new(), message: "found".to_owned(), severity: Severity::Error }
    }

    fn files(text: &str) -> ScanInput {
        ScanInput { files: vec![TextFile { path: "a.txt".to_owned(), text: text.to_owned() }], errors: Vec::new(), too_large: Vec::new() }
    }

    #[test]
    fn a_stored_result_is_reused_and_a_changed_file_runs_again() {
        let rules = [rule("TOKEN-[0-9]{4}")];
        let memory = Memory::default();
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[], cache: Some(&memory), history: None, root: std::path::PathBuf::new(), rule_excludes: &[] };
        let first = gate.execute(&files("TOKEN-1234"));
        assert_eq!(first.summary, "1 rule(s), 1 finding(s)");
        assert_eq!(memory.0.borrow().len(), 1);
        // A poisoned entry shows the second run reads the store instead of scanning.
        let key = memory.0.borrow().keys().next().cloned().expect("one entry");
        memory.write(&key, "[]");
        assert_eq!(gate.execute(&files("TOKEN-1234")).findings.len(), 0);
        assert_eq!(first.findings.len(), 1);
        assert_eq!(gate.execute(&files("TOKEN-9999")).findings.len(), 1);
        memory.write(&key, "not json");
        assert_eq!(gate.execute(&files("TOKEN-1234")).findings.len(), 1);
    }

    #[test]
    fn a_rule_the_engine_gives_up_on_is_not_scanned_and_nothing_is_stored() {
        let rules = [rule(r"(?:a+)+\bX")];
        let memory = Memory::default();
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[], cache: Some(&memory), history: None, root: std::path::PathBuf::new(), rule_excludes: &[] };
        let outcome = gate.execute(&files(&"a".repeat(64)));
        assert_eq!((outcome.status, outcome.warnings), (Status::Passed, 1));
        assert!(outcome.summary.ends_with("1 not scanned"));
        assert!(outcome.findings[0].message.ends_with(OVER_BUDGET));
        assert!(memory.0.borrow().is_empty());
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    use crate::domain::gate::Status;
    use crate::domain::secrets::history::{AddedLine, GitHistory, HistoryPatch, HistoryUnavailable};
    use std::path::Path;
    use ward_analysis_engine::domain::regex::JavaRegex;

    struct Fake(Result<Vec<HistoryPatch>, String>);

    impl GitHistory for Fake {
        fn patches(&self, _root: &Path, since: Option<&str>, sink: &mut dyn FnMut(Vec<HistoryPatch>)) -> Result<(), HistoryUnavailable> {
            assert_eq!(since, Some("2026-01-01"));
            self.0.clone().map(sink).map_err(HistoryUnavailable)
        }
    }

    fn patch(path: &str, lines: &[(u32, &str)]) -> HistoryPatch {
        HistoryPatch { commit: "abc12345".to_owned(), path: path.to_owned(), lines: lines.iter().map(|(number, text)| AddedLine { number: *number, text: (*text).to_owned() }).collect() }
    }

    fn rules() -> Vec<SecretRule> {
        vec![SecretRule { id: "ward:secrets/t".to_owned(), regex: JavaRegex::new("TOKEN-[0-9]{4}").ok(), path: None, keywords: Vec::new(), entropy: None, secret_group: 0, multiline: false, allowlists: Vec::new(), message: "found".to_owned(), severity: Severity::Error }]
    }

    fn outcome(git: &Fake, excluded: &[regex::Regex]) -> GateOutcome {
        let rules = rules();
        let history = History { git, since: Some("2026-01-01".to_owned()), excluded };
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[], cache: None, history: Some(history), root: std::path::PathBuf::new(), rule_excludes: &[] };
        gate.execute(&ScanInput { files: Vec::new(), errors: Vec::new(), too_large: Vec::new() })
    }

    #[test]
    fn a_finding_in_a_commit_has_the_post_image_line_and_names_the_commit() {
        let git = Fake(Ok(vec![patch("a.txt", &[(7, "clean"), (20, "x TOKEN-1234")]), patch("skip/b.txt", &[(1, "TOKEN-9999")])]));
        let excluded = SecretsGate::excludes("s", &["skip/**".to_owned()]).expect("valid glob");
        let result = outcome(&git, &excluded);
        assert_eq!(result.status, Status::Failed);
        assert_eq!(result.findings.len(), 1);
        let found = &result.findings[0];
        assert_eq!((found.file.as_deref(), found.line, found.column), (Some("a.txt"), Some(20), Some(3)));
        assert_eq!(found.message, "found in commit abc12345");
    }

    #[test]
    fn a_history_that_cannot_be_read_is_an_execution_error() {
        let result = outcome(&Fake(Err("the clone is shallow".to_owned())), &[]);
        assert_eq!(result.status, Status::ExecutionError);
        assert!(result.summary.contains("shallow"));
    }
}
