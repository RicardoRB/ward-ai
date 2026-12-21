//! The prompt scan of one `secrets` check: the bundled rules as `ward-rules.toml` selects them,
//! the files the prompt names read through the check's `exclude-paths` and the Git ignore list.

use crate::application::analysis::RuleConfigurationFiles;
use crate::application::prompt_guard::PromptScans;
use crate::domain::config::GateConfiguration;
use crate::domain::process::CommandExecutor;
use crate::domain::prompt::{PromptFinding, PromptInput};
use crate::infrastructure::format::git_ignored;
use std::path::Path;
use std::rc::Rc;
use ward_native_gates::application::secrets::SecretsGate;
use ward_native_gates::application::secrets_selection::select;
use ward_native_gates::domain::secrets::prompt::PromptInput as NativeInput;
use ward_native_gates::infrastructure::secrets::{bundled_allowlist, bundled_definitions, rule_of, scan_prompt};

pub struct NativePromptScans {
    executor: Rc<dyn CommandExecutor>,
    configurations: Rc<dyn RuleConfigurationFiles>,
}

impl NativePromptScans {
    pub fn new(executor: Rc<dyn CommandExecutor>, configurations: Rc<dyn RuleConfigurationFiles>) -> NativePromptScans {
        NativePromptScans { executor, configurations }
    }
}

impl PromptScans for NativePromptScans {
    fn scan(&self, root: &Path, check: &GateConfiguration, input: &PromptInput) -> Result<Vec<PromptFinding>, String> {
        let excludes = SecretsGate::excludes(&check.name, &check.exclude_paths).map_err(|problems| problems.join(" "))?;
        let catalog = bundled_definitions().map_err(|_| "the bundled secret rules could not be loaded".to_owned())?;
        let allowlist = bundled_allowlist().map_err(|_| "the bundled secret rules could not be loaded".to_owned())?;
        let file = self.configurations.read(root, None);
        let selected = select(file.as_ref(), &catalog, |definition| rule_of(definition).map_err(|error| error.0)).map_err(|problems| problems.join(" "))?;
        let ignored = git_ignored(self.executor.as_ref(), root);
        let native = NativeInput { message: input.message.clone(), files: input.files.clone() };
        let global = [allowlist];
        let found = scan_prompt(root, &native, (&selected.rules, &global), &ignored, &|path| excludes.iter().any(|glob| glob.is_match(path)))?;
        Ok(found
            .into_iter()
            .filter(|hit| !selected.excludes.iter().any(|(id, patterns)| *id == hit.rule_id && hit.file.as_deref().is_some_and(|file| patterns.iter().any(|pattern| pattern.is_whole_match(file)))))
            .map(|hit| PromptFinding { file: hit.file, rule_id: hit.rule_id, line: hit.line, column: hit.column })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::analysis::FileSystemRuleConfigurations;
    use crate::infrastructure::process::ProcessCommandExecutor;

    #[test]
    fn a_secret_in_the_message_or_a_referenced_file_is_found_and_ward_rules_toml_applies() {
        let root = std::env::temp_dir().join(format!("ward-prompt-scans-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&root));
        assert!(std::fs::create_dir_all(&root).is_ok());
        // Built at run time so this file holds no token-shaped literal.
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(std::fs::write(root.join("leak.txt"), format!("token = \"{token}\"\n")).is_ok());
        let scans = NativePromptScans::new(Rc::new(ProcessCommandExecutor), Rc::new(FileSystemRuleConfigurations));
        let check = GateConfiguration { gate_type: "secrets".to_owned(), ..GateConfiguration::simple("secrets", true, &[]) };
        let inline = scans.scan(&root, &check, &PromptInput::message(&format!("key {token}"))).unwrap();
        assert!(!inline.is_empty() && inline.iter().all(|hit| hit.file.is_none()));
        let attached = scans.scan(&root, &check, &PromptInput::message("see @leak.txt")).unwrap();
        assert!(attached.iter().all(|hit| hit.file.as_deref() == Some("leak.txt")));
        let excluded = GateConfiguration { exclude_paths: vec!["leak.txt".to_owned()], ..check.clone() };
        assert!(scans.scan(&root, &excluded, &PromptInput::message("see @leak.txt")).unwrap().is_empty());
        assert!(std::fs::write(root.join("ward-rules.toml"), "version = 1\n[rules.secrets.no-such-rule]\nseverity = \"warning\"\n").is_ok());
        assert!(scans.scan(&root, &check, &PromptInput::message("x")).is_err());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&root));
    }
}
