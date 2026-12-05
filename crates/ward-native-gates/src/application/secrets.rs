//! The `secrets` gate: runs the secret rules over the text files of a project.

use crate::domain::gate::{Finding, GateOutcome, Severity, Status};
use crate::domain::secrets::{exclude_glob, Allowlist, SecretRule, TextFile};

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
        let mut findings = self.findings(&input.files);
        findings.extend(input.too_large.iter().map(|path| self.finding("not-scanned", Severity::Warning, "the file is larger than 8 MiB, so it was not scanned", Some(path), (0, 0))));
        log::debug!("event=secrets-run files={} rules={} findings={}", input.files.len(), self.rules.len(), findings.len());
        let mut outcome = GateOutcome::of_findings(&self.name, &format!("{} file(s) scanned", input.files.len()), findings);
        if outcome.status == Status::Passed && outcome.warnings > 0 {
            outcome.summary = format!("{}, {} not scanned", outcome.summary, input.too_large.len());
        }
        outcome
    }

    fn findings(&self, files: &[TextFile]) -> Vec<Finding> {
        let mut found: Vec<Finding> = files
            .iter()
            .flat_map(|file| self.rules.iter().flat_map(move |rule| rule.matches(file, self.global).into_iter().map(move |hit| (file, rule, hit))))
            .map(|(file, rule, hit)| self.finding(&rule.id, Severity::Error, &rule.message, Some(&file.path), (hit.line, hit.column)))
            .collect();
        found.sort_by(|left, right| (&left.file, left.line, left.column, &left.rule).cmp(&(&right.file, right.line, right.column, &right.rule)));
        found
    }

    fn finding(&self, rule: &str, severity: Severity, message: &str, file: Option<&String>, at: (u32, u32)) -> Finding {
        let located = |value: u32| (value > 0).then_some(value);
        Finding { gate: self.name.clone(), tool: TOOL.to_owned(), rule: rule.to_owned(), severity, message: message.to_owned(), file: file.cloned(), line: located(at.0), column: located(at.1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        }]
    }

    fn input(files: &[(&str, &str)]) -> ScanInput {
        ScanInput { files: files.iter().map(|(path, text)| TextFile { path: (*path).to_owned(), text: (*text).to_owned() }).collect(), errors: Vec::new(), too_large: Vec::new() }
    }

    #[test]
    fn findings_name_file_line_and_column_in_report_order() {
        let rules = gate_rules();
        let gate = SecretsGate { name: "secrets".to_owned(), rules: &rules, global: &[] };
        let outcome = gate.execute(&input(&[("b.txt", "x\n  TOKEN-1234"), ("a.txt", "TOKEN-0000"), ("c.txt", "clean")]));
        assert_eq!((outcome.status, outcome.errors), (Status::Failed, 2));
        let places: Vec<(Option<String>, Option<u32>, Option<u32>)> = outcome.findings.iter().map(|f| (f.file.clone(), f.line, f.column)).collect();
        assert_eq!(places, [(Some("a.txt".to_owned()), Some(1), Some(1)), (Some("b.txt".to_owned()), Some(2), Some(3))]);
        assert_eq!(outcome.findings[0].rule, "ward:secrets/t");
    }

    #[test]
    fn an_unreadable_file_is_an_execution_error_and_a_large_one_a_warning() {
        let rules = gate_rules();
        let gate = SecretsGate { name: "s".to_owned(), rules: &rules, global: &[] };
        let broken = ScanInput { errors: vec!["x: the file could not be read".to_owned()], ..input(&[]) };
        assert_eq!(gate.execute(&broken).status, Status::ExecutionError);
        let large = ScanInput { too_large: vec!["big.bin".to_owned()], ..input(&[("a", "")]) };
        let outcome = gate.execute(&large);
        assert_eq!((outcome.status, outcome.warnings), (Status::Passed, 1));
        assert!(outcome.summary.ends_with("1 not scanned"));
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
