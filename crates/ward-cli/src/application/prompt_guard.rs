//! The guard of the agent prompt hooks: scans a submitted prompt for secrets with the `secrets`
//! checks whose `[checks.<name>.prompts]` table is enabled. A project without `ward.toml`, or with
//! no such check, scans nothing, and a prompt that cannot be scanned is never let through.

use crate::domain::config::{ConfigurationReader, GateConfiguration, FILE_NAME};
use crate::domain::partial::PathExistence;
use crate::domain::project::ProjectInspection;
use crate::domain::prompt::{PromptFinding, PromptInput};
use std::path::Path;

const MAX_LISTED: usize = 10;
const ADVICE: &str = "Remove the secret from the prompt, and rotate it if it was ever shared.";

/// Scans one prompt for the rules of one check.
pub trait PromptScans {
    /// The findings of `input` for the project at `root`.
    ///
    /// # Errors
    /// Fails with a message that holds no text of the prompt.
    fn scan(&self, root: &Path, check: &GateConfiguration, input: &PromptInput) -> Result<Vec<PromptFinding>, String>;
}

pub struct PromptGuard {
    inspection: Box<dyn ProjectInspection>,
    reader: Box<dyn ConfigurationReader>,
    existence: Box<dyn PathExistence>,
    scans: Box<dyn PromptScans>,
}

impl PromptGuard {
    pub fn new(inspection: Box<dyn ProjectInspection>, reader: Box<dyn ConfigurationReader>, existence: Box<dyn PathExistence>, scans: Box<dyn PromptScans>) -> PromptGuard {
        PromptGuard { inspection, reader, existence, scans }
    }

    /// The findings of `input` for the project at `directory`; none when no check scans prompts.
    ///
    /// # Errors
    /// Fails with a message when the configuration or the scan fails.
    pub fn scan(&self, directory: &Path, input: &PromptInput) -> Result<Vec<PromptFinding>, String> {
        let Some(project) = self.inspection.detect(directory) else { return Ok(Vec::new()) };
        let file = project.root.join(FILE_NAME);
        if !self.existence.exists(&file) {
            return Ok(Vec::new());
        }
        let configuration = self.reader.read(&file).map_err(|error| error.to_string())?;
        let checks: Vec<&GateConfiguration> = configuration.checks.iter().filter(|check| check.enabled && check.gate_type == "secrets" && check.secrets.scan_prompts).collect();
        log::info!("event=prompt-guard checks={}", checks.len());
        let mut found = Vec::new();
        for check in checks {
            found.extend(self.scans.scan(&project.root, check, input)?);
        }
        Ok(found)
    }

    /// The reason to block `input`, or none to let it through. The reason names rules and places and
    /// never repeats the secret; the log holds the rule ids and the decision, nothing of the prompt.
    pub fn block_reason(&self, directory: &Path, input: &PromptInput) -> Option<String> {
        match self.scan(directory, input) {
            Ok(found) if found.is_empty() => {
                log::info!("event=prompt-hook decision=allow");
                None
            }
            Ok(found) => {
                let mut rules: Vec<&str> = found.iter().map(|finding| finding.rule_id.as_str()).collect();
                rules.dedup();
                log::info!("event=prompt-hook decision=block rules={}", rules.join(","));
                Some(message(&found))
            }
            Err(why) => {
                log::info!("event=prompt-hook decision=block reason=scan-failed");
                Some(format!("Ward could not scan this prompt, so it was not sent: {why}"))
            }
        }
    }
}

fn message(found: &[PromptFinding]) -> String {
    let mut text = String::from("Ward blocked this prompt: it contains a secret.");
    for finding in found.iter().take(MAX_LISTED) {
        text.push_str(&format!("\n- {}", place(finding)));
    }
    if found.len() > MAX_LISTED {
        text.push_str(&format!("\n- and {} more", found.len() - MAX_LISTED));
    }
    format!("{text}\n{ADVICE}")
}

fn place(finding: &PromptFinding) -> String {
    let at = finding.file.as_ref().map_or_else(|| "in the message".to_owned(), |file| format!("in {file}"));
    format!("{} {at}, line {}, column {}", finding.rule_id, finding.line, finding.column)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::config::{SecretsSettings, WardConfiguration, WardError};
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    struct Detected(Option<Project>);
    impl ProjectInspection for Detected {
        fn detect(&self, _: &Path) -> Option<Project> {
            self.0.clone()
        }
    }

    struct Configured(Result<WardConfiguration, String>);
    impl ConfigurationReader for Configured {
        fn read(&self, _: &Path) -> Result<WardConfiguration, WardError> {
            self.0.clone().map_err(|message| WardError::new(&message))
        }
    }

    struct Exists(bool);
    impl PathExistence for Exists {
        fn exists(&self, _: &Path) -> bool {
            self.0
        }
        fn canonical(&self, path: &Path) -> PathBuf {
            path.to_path_buf()
        }
    }

    struct Scans(Result<Vec<PromptFinding>, String>);
    impl PromptScans for Scans {
        fn scan(&self, _: &Path, _: &GateConfiguration, _: &PromptInput) -> Result<Vec<PromptFinding>, String> {
            self.0.clone()
        }
    }

    fn check(kind: &str, scan_prompts: bool, enabled: bool) -> GateConfiguration {
        GateConfiguration { gate_type: kind.to_owned(), secrets: SecretsSettings { scan_prompts, ..SecretsSettings::default() }, ..GateConfiguration::simple(kind, enabled, &[]) }
    }

    fn guard(checks: Vec<GateConfiguration>, found: Result<Vec<PromptFinding>, String>) -> PromptGuard {
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        PromptGuard::new(Box::new(Detected(Some(project))), Box::new(Configured(Ok(WardConfiguration { checks, max_findings: 50, cache: Default::default() }))), Box::new(Exists(true)), Box::new(Scans(found)))
    }

    fn hit(file: Option<&str>, line: u32) -> PromptFinding {
        PromptFinding { file: file.map(str::to_owned), rule_id: "ward:secrets/x".to_owned(), line, column: 3 }
    }

    #[test]
    fn only_an_enabled_secrets_check_with_prompts_enabled_scans() {
        let input = PromptInput::message("hi");
        let off = guard(vec![check("secrets", false, true), check("secrets", true, false), check("lint", true, true)], Ok(vec![hit(None, 1)]));
        assert_eq!(off.scan(Path::new("."), &input), Ok(Vec::new()));
        let on = guard(vec![check("secrets", true, true)], Ok(vec![hit(None, 1)]));
        assert_eq!(on.scan(Path::new("."), &input).unwrap().len(), 1);
    }

    #[test]
    fn a_project_without_ward_toml_or_a_project_scans_nothing() {
        let input = PromptInput::message("hi");
        let none = PromptGuard::new(Box::new(Detected(None)), Box::new(Configured(Err("x".to_owned()))), Box::new(Exists(true)), Box::new(Scans(Ok(vec![hit(None, 1)]))));
        assert_eq!(none.scan(Path::new("."), &input), Ok(Vec::new()));
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        let missing = PromptGuard::new(Box::new(Detected(Some(project))), Box::new(Configured(Err("x".to_owned()))), Box::new(Exists(false)), Box::new(Scans(Ok(vec![hit(None, 1)]))));
        assert_eq!(missing.scan(Path::new("."), &input), Ok(Vec::new()));
    }

    #[test]
    fn a_secret_blocks_with_its_places_and_never_the_secret() {
        let input = PromptInput::message("hi");
        let blocked = guard(vec![check("secrets", true, true)], Ok(vec![hit(None, 2), hit(Some("a.txt"), 5)])).block_reason(Path::new("."), &input).unwrap();
        assert_eq!(blocked, format!("Ward blocked this prompt: it contains a secret.\n- ward:secrets/x in the message, line 2, column 3\n- ward:secrets/x in a.txt, line 5, column 3\n{ADVICE}"));
        let many = guard(vec![check("secrets", true, true)], Ok((1..=12).map(|line| hit(None, line)).collect())).block_reason(Path::new("."), &input).unwrap();
        assert!(many.contains("\n- and 2 more\n"));
    }

    #[test]
    fn a_clean_prompt_passes_and_one_that_cannot_be_scanned_is_blocked() {
        let input = PromptInput::message("hi");
        assert_eq!(guard(vec![check("secrets", true, true)], Ok(Vec::new())).block_reason(Path::new("."), &input), None);
        let failed = guard(vec![check("secrets", true, true)], Err("a file is unreadable".to_owned())).block_reason(Path::new("."), &input);
        assert_eq!(failed.as_deref(), Some("Ward could not scan this prompt, so it was not sent: a file is unreadable"));
        let broken = PromptGuard::new(Box::new(Detected(Some(Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None)))), Box::new(Configured(Err("bad ward.toml".to_owned()))), Box::new(Exists(true)), Box::new(Scans(Ok(Vec::new()))));
        assert!(broken.block_reason(Path::new("."), &input).unwrap().ends_with("bad ward.toml"));
    }
}
