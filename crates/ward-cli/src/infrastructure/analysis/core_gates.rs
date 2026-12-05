//! The native gates of `ward-native-gates` that are wired in: `secrets`. Every other native type
//! goes to the gates behind this one.

use crate::application::gates::NativeGates;
use crate::domain::config::GateConfiguration;
use crate::domain::finding::{Finding, FindingSeverity, GateFindings};
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use crate::infrastructure::format::git_ignored;
use std::rc::Rc;
use ward_native_gates::application::secrets::{ScanInput, SecretsGate};
use ward_native_gates::domain::gate::{Finding as NativeFinding, GateOutcome, Severity, Status};
use ward_native_gates::infrastructure::secrets::{bundled_rules, read_text, FileResultCache};

pub struct CoreNativeGates {
    executor: Rc<dyn CommandExecutor>,
    others: Box<dyn NativeGates>,
}

impl CoreNativeGates {
    pub fn new(executor: Rc<dyn CommandExecutor>, others: Box<dyn NativeGates>) -> CoreNativeGates {
        CoreNativeGates { executor, others }
    }
}

impl NativeGates for CoreNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &[String]) -> Box<dyn QualityGate> {
        if check.gate_type == "secrets" {
            return Box::new(SecretsQualityGate { check: check.clone(), focus: focus.to_vec(), executor: Rc::clone(&self.executor) });
        }
        self.others.create(check, focus)
    }
}

struct SecretsQualityGate {
    check: GateConfiguration,
    focus: Vec<String>,
    executor: Rc<dyn CommandExecutor>,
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
        let Ok((rules, global)) = bundled_rules() else {
            return failure(name, "the bundled secret rules could not be loaded");
        };
        let ignored = git_ignored(self.executor.as_ref(), &project.root);
        let read = read_text(&project.root, &self.focus, &ignored, &|path| excludes.iter().any(|glob| glob.is_match(path)));
        let input = ScanInput { files: read.files, errors: read.errors, too_large: read.too_large };
        let cache = FileResultCache::new(&project.root);
        into_result(SecretsGate { name: name.clone(), rules: &rules, global: &global, cache: Some(&cache) }.execute(&input))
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
        confidence: None,
        assumptions: Vec::new(),
    }
}

/// The report entry of a native gate outcome.
pub fn into_result(outcome: GateOutcome) -> GateResult {
    let status = match outcome.status {
        Status::Passed => GateStatus::Passed,
        Status::Failed => GateStatus::Failed,
        Status::ExecutionError => GateStatus::ExecutionError,
    };
    let stderr = if status == GateStatus::ExecutionError { outcome.summary.clone() } else { outcome.stderr };
    GateResult {
        summary: Some(outcome.summary),
        stderr,
        errors: u32::try_from(outcome.errors).ok(),
        warnings: u32::try_from(outcome.warnings).ok(),
        findings: GateFindings::of(outcome.findings.into_iter().map(finding).collect()),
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
        CoreNativeGates::new(Rc::new(ProcessCommandExecutor), Box::new(UnavailableNativeGates))
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-core-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
        let found = gates().create(&check, &[]).execute(&project(dir.clone()));
        assert_eq!(found.status, GateStatus::Failed);
        assert!(found.errors.is_some_and(|count| count >= 1));
        let excluded = GateConfiguration { exclude_paths: vec!["leak.txt".to_owned()], ..check.clone() };
        assert_eq!(gates().create(&excluded, &[]).execute(&project(dir.clone())).status, GateStatus::Passed);
        let bad = GateConfiguration { exclude_paths: vec!["[".to_owned()], ..check };
        assert_eq!(gates().create(&bad, &[]).execute(&project(dir.clone())).status, GateStatus::ExecutionError);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_native_types_still_go_to_the_gates_behind() {
        let check = GateConfiguration { gate_type: "coverage".to_owned(), ..GateConfiguration::simple("cov", true, &[]) };
        let dir = scratch("other");
        assert_eq!(gates().create(&check, &[]).execute(&project(dir.clone())).status, GateStatus::Unavailable);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
