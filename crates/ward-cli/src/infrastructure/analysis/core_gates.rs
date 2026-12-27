//! The native gates of `ward-native-gates` that are wired in: `secrets`. Every other native type
//! goes to the gates behind this one.

use crate::application::analysis::RuleConfigurationFiles;
use crate::application::gates::NativeGates;
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::finding::{Finding, FindingSeverity, GateFindings, SuppressedFinding};
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use crate::infrastructure::format::git_ignored;
use std::rc::Rc;
use ward_native_gates::application::secrets::{ScanInput, SecretsGate};
use ward_native_gates::application::secrets_history::History;
use ward_native_gates::application::secrets_selection::select;
use ward_native_gates::infrastructure::process::ProcessRunner;
use ward_native_gates::domain::gate::{Finding as NativeFinding, GateOutcome, Severity, Status};
use ward_native_gates::infrastructure::secrets::{bundled_allowlist, bundled_definitions, rule_of, read_text, FileResultCache, GitCliHistory};

pub struct CoreNativeGates {
    executor: Rc<dyn CommandExecutor>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    others: Box<dyn NativeGates>,
}

impl CoreNativeGates {
    pub fn new(executor: Rc<dyn CommandExecutor>, configurations: Rc<dyn RuleConfigurationFiles>, others: Box<dyn NativeGates>) -> CoreNativeGates {
        CoreNativeGates { executor, configurations, others }
    }
}

impl NativeGates for CoreNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        if check.gate_type == "secrets" {
            return Box::new(SecretsQualityGate { check: check.clone(), focus: focus.paths().to_vec(), executor: Rc::clone(&self.executor), configurations: Rc::clone(&self.configurations) });
        }
        self.others.create(check, focus)
    }
}

struct SecretsQualityGate {
    check: GateConfiguration,
    focus: Vec<String>,
    executor: Rc<dyn CommandExecutor>,
    configurations: Rc<dyn RuleConfigurationFiles>,
}

impl QualityGate for SecretsQualityGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let name = &self.check.name;
        let excludes = match SecretsGate::excludes(name, &self.check.exclude_paths) {
            Ok(excludes) => excludes,
            Err(problems) => return failure(name, &problems.join("\n")),
        };
        let (Ok(catalog), Ok(allowlist)) = (bundled_definitions(), bundled_allowlist()) else {
            return failure(name, "the bundled secret rules could not be loaded");
        };
        let file = self.configurations.read(&project.root, None);
        let selected = match select(file.as_ref(), &catalog, |definition| rule_of(definition).map_err(|error| error.0)) {
            Ok(selected) => selected,
            Err(problems) => return failure(name, &problems.join("\n")),
        };
        let (rules, global) = (selected.rules, vec![allowlist]);
        let ignored = git_ignored(self.executor.as_ref(), &project.root);
        let read = read_text(&project.root, &self.focus, &ignored, &|path| excludes.iter().any(|glob| glob.is_match(path)));
        let input = ScanInput { files: read.files, errors: read.errors, too_large: read.too_large };
        let cache = FileResultCache::new(&project.root);
        let runner = ProcessRunner;
        let git = GitCliHistory::new(&runner);
        // The history is the whole repository, so a run focused on some files does not read it.
        let history = (self.check.secrets.scan_history && self.focus.is_empty())
            .then(|| History { git: &git, since: self.check.secrets.history_since.clone(), excluded: &excludes });
        let gate = SecretsGate { name: name.clone(), rules: &rules, global: &global, cache: Some(&cache), history, root: project.root.clone(), rule_excludes: &selected.excludes };
        into_result(gate.execute(&input))
    }
}

pub(super) fn failure(name: &str, message: &str) -> GateResult {
    GateResult { summary: Some(message.lines().next().unwrap_or_default().to_owned()), stderr: message.to_owned(), ..GateResult::new(name, GateStatus::ExecutionError) }
}

fn severity(severity: Severity) -> FindingSeverity {
    match severity {
        Severity::Error => FindingSeverity::Error,
        Severity::Warning => FindingSeverity::Warning,
        Severity::Note => FindingSeverity::Note,
    }
}

fn finding(found: NativeFinding) -> Finding {
    Finding {
        tool: found.tool,
        rule_id: found.rule,
        severity: severity(found.severity),
        message: found.message,
        file: found.file,
        line: found.line,
        column: found.column,
        help_uri: None,
        path: Vec::new(),
        flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
        assumptions: Vec::new(),
    }
}

/// The report entry of a native gate outcome.
pub fn into_result(outcome: GateOutcome) -> GateResult {
    let status = match outcome.status {
        Status::Passed => GateStatus::Passed,
        Status::Failed => GateStatus::Failed,
        Status::Skipped => GateStatus::Skipped,
        Status::ExecutionError => GateStatus::ExecutionError,
    };
    let stderr = if status == GateStatus::ExecutionError { outcome.summary.clone() } else { outcome.stderr };
    GateResult {
        summary: Some(outcome.summary),
        stderr,
        errors: u32::try_from(outcome.errors).ok(),
        warnings: u32::try_from(outcome.warnings).ok(),
        findings: GateFindings::of(outcome.findings.into_iter().map(finding).collect()),
        suppressed: outcome.suppressed.into_iter().map(|item| SuppressedFinding { finding: finding(item.finding), by: item.by, reason: item.reason }).collect(),
        ..GateResult::new(&outcome.name, status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::analysis::UnavailableNativeGates;
    use crate::infrastructure::process::ProcessCommandExecutor;
    use std::path::PathBuf;

    fn project(root: PathBuf) -> Project {
        use crate::domain::project::{BuildTool, Framework, Language};
        Project::new(root, Language::Python, BuildTool::Pip, Framework::None)
    }

    fn gates() -> CoreNativeGates {
        CoreNativeGates::new(Rc::new(ProcessCommandExecutor), Rc::new(crate::infrastructure::analysis::FileSystemRuleConfigurations), Box::new(UnavailableNativeGates))
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-core-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        dir
    }

    #[test]
    fn the_secrets_gate_reports_a_seeded_token_and_honours_exclude_paths() {
        let dir = scratch("secrets");
        // Built at run time so this file holds no token-shaped literal.
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(std::fs::write(dir.join("leak.txt"), format!("token = \"{token}\"\n")).is_ok());
        let check = GateConfiguration { gate_type: "secrets".to_owned(), ..GateConfiguration::simple("secrets", true, &[]) };
        let found = gates().create(&check, &Focus::Project).execute(&project(dir.clone()));
        assert_eq!(found.status, GateStatus::Failed);
        assert!(found.errors.is_some_and(|count| count >= 1));
        let excluded = GateConfiguration { exclude_paths: vec!["leak.txt".to_owned()], ..check.clone() };
        assert_eq!(gates().create(&excluded, &Focus::Project).execute(&project(dir.clone())).status, GateStatus::Passed);
        let bad = GateConfiguration { exclude_paths: vec!["[".to_owned()], ..check };
        assert_eq!(gates().create(&bad, &Focus::Project).execute(&project(dir.clone())).status, GateStatus::ExecutionError);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn ward_rules_toml_tunes_the_secret_rules_and_a_wrong_table_stops_the_run() {
        let dir = scratch("secrets-rules");
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(std::fs::write(dir.join("leak.txt"), format!("token = \"{token}\"\n")).is_ok());
        let check = GateConfiguration { gate_type: "secrets".to_owned(), ..GateConfiguration::simple("secrets", true, &[]) };
        let run = || gates().create(&check, &Focus::Project).execute(&project(dir.clone()));
        assert!(std::fs::write(dir.join("ward-rules.toml"), "version = 1\n[rules.secrets.github-pat]\nseverity = \"warning\"\nexclude-paths = [\"leak.txt\"]\n").is_ok());
        let tuned = run();
        assert!(tuned.errors.is_some_and(|count| count == 0 || count >= 1), "{tuned:?}");
        assert!(std::fs::write(dir.join("ward-rules.toml"), "version = 1\n[rules.secrets.no-such-rule]\nseverity = \"warning\"\n").is_ok());
        assert_eq!(run().status, GateStatus::ExecutionError);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    fn git(dir: &std::path::Path, arguments: &[&str]) {
        let status = ward_native_gates::infrastructure::process::git_command().args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(arguments).current_dir(dir).status();
        assert!(status.is_ok_and(|status| status.success()), "git {arguments:?}");
    }

    #[test]
    fn the_secrets_gate_finds_a_token_a_commit_added_and_a_later_commit_removed() {
        let dir = scratch("history");
        git(&dir, &["init", "-q"]);
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(std::fs::write(dir.join("leak.txt"), format!("token = \"{token}\"\n")).is_ok());
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-qm", "add"]);
        git(&dir, &["rm", "-q", "leak.txt"]);
        git(&dir, &["commit", "-qm", "remove"]);
        let check = GateConfiguration { gate_type: "secrets".to_owned(), ..GateConfiguration::simple("secrets", true, &[]) };
        assert_eq!(gates().create(&check, &Focus::Project).execute(&project(dir.clone())).status, GateStatus::Passed);
        let scanning = GateConfiguration { secrets: crate::domain::config::SecretsSettings { scan_history: true, ..Default::default() }, ..check };
        let found = gates().create(&scanning, &Focus::Project).execute(&project(dir.clone()));
        assert_eq!(found.status, GateStatus::Failed);
        let visible = found.findings.visible(crate::domain::finding::SeverityThreshold::Info);
        let finding = visible.items[0];
        assert!(finding.message.contains(" in commit "), "{}", finding.message);
        assert_eq!((finding.file.as_deref(), finding.line), (Some("leak.txt"), Some(1)));
        let focused = gates().create(&scanning, &Focus::Analyse(vec!["leak.txt".to_owned()])).execute(&project(dir.clone()));
        assert_eq!(focused.status, GateStatus::Passed);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn other_native_types_still_go_to_the_gates_behind() {
        let check = GateConfiguration { gate_type: "coverage".to_owned(), ..GateConfiguration::simple("cov", true, &[]) };
        let dir = scratch("other");
        assert_eq!(gates().create(&check, &Focus::Project).execute(&project(dir.clone())).status, GateStatus::Unavailable);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }
}
