//! Scans one prompt with the bundled secret rules: reads the files it attaches or references, then
//! hands everything to the use case. The agent hooks call this.

use super::read_text;
use crate::application::secrets::ScanInput;
use crate::application::secrets_prompt::PromptScan;
use crate::domain::secrets::prompt::{relative_files, PromptFinding, PromptInput};
use crate::domain::secrets::{Allowlist, SecretRule};
use std::collections::BTreeSet;
use std::path::Path;

/// Where `rules` (and the `global` allowlists) match in `input`, message first, then each file.
///
/// `ignored` holds the
/// paths Git ignores and `excluded` the paths of the check's `exclude-paths`; neither is read.
///
/// # Errors
/// Fails, with a message that holds no text of the prompt, when the prompt cannot be scanned
/// completely.
pub fn scan_prompt(root: &Path, input: &PromptInput, rules: (&[SecretRule], &[Allowlist]), ignored: &BTreeSet<String>, excluded: &dyn Fn(&str) -> bool) -> Result<Vec<PromptFinding>, String> {
    let files = relative_files(root, input);
    let attached = if files.is_empty() {
        ScanInput { files: Vec::new(), errors: Vec::new(), too_large: Vec::new() }
    } else {
        let read = read_text(root, &files, ignored, excluded);
        ScanInput { files: read.files, errors: read.errors, too_large: read.too_large }
    };
    PromptScan { rules: rules.0, global: rules.1 }.scan(input, &attached)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_referenced_file_is_read_and_the_message_is_scanned_without_a_path() {
        let root = std::env::temp_dir().join(format!("ward-prompt-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        assert!(std::fs::create_dir_all(&root).is_ok());
        // Built at run time so this file holds no token-shaped literal.
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(std::fs::write(root.join("leak.txt"), format!("token = \"{token}\"\n")).is_ok());
        let none = BTreeSet::new();
        let (rules, global) = crate::infrastructure::secrets::bundled_rules().expect("rules");
        let rules = (rules.as_slice(), global.as_slice());
        let found = scan_prompt(&root, &PromptInput::message("look at @leak.txt and @missing.txt"), rules, &none, &|_| false).expect("scans");
        assert!(!found.is_empty() && found.iter().all(|hit| hit.file.as_deref() == Some("leak.txt") && hit.line == 1));
        let inline = scan_prompt(&root, &PromptInput::message(&format!("key {token}")), rules, &none, &|_| false).expect("scans");
        assert!(inline.iter().all(|hit| hit.file.is_none()) && !inline.is_empty());
        let excluded = scan_prompt(&root, &PromptInput::message("@leak.txt"), rules, &none, &|path| path == "leak.txt").expect("scans");
        assert!(excluded.is_empty());
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
