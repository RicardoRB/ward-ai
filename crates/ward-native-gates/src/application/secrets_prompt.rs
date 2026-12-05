//! Scans an agent prompt with the secret rules. The message has no path, so rules that read paths
//! skip it and path allowlists do not apply; an attached file keeps its path and the check's
//! `exclude-paths`. The prompt is never cached or written anywhere, and a finding holds no text
//! of it.

use super::secrets::ScanInput;
use crate::domain::secrets::prompt::{PromptFinding, PromptInput};
use crate::domain::secrets::{Allowlist, SecretRule, TextFile};

pub struct PromptScan<'a> {
    pub rules: &'a [SecretRule],
    pub global: &'a [Allowlist],
}

impl PromptScan<'_> {
    /// Where the rules match in `input`, message first, then each file of `attached` (read by the
    /// caller from the paths of `relative_files`).
    ///
    /// # Errors
    /// Fails, with a message that holds no text of the prompt, when the prompt cannot be scanned
    /// completely: an attached file that cannot be read or is too large, or a rule that gave up.
    pub fn scan(&self, input: &PromptInput, attached: &ScanInput) -> Result<Vec<PromptFinding>, String> {
        let mut failures: Vec<String> = attached.errors.clone();
        failures.extend(attached.too_large.iter().map(|path| format!("no rule in {path}")));
        let message = TextFile { path: String::new(), text: input.message.clone() };
        let mut found = Vec::new();
        for text in std::iter::once(&message).chain(&attached.files) {
            for rule in self.rules {
                let run = rule.run(text, self.global);
                if run.over_budget {
                    failures.push(if text.path.is_empty() { rule.id.clone() } else { format!("{} in {}", rule.id, text.path) });
                }
                found.extend(run.matches.into_iter().map(|hit| PromptFinding { file: (!text.path.is_empty()).then(|| text.path.clone()), rule_id: rule.id.clone(), line: hit.line.max(1), column: hit.column.max(1) }));
            }
        }
        if !failures.is_empty() {
            return Err(format!("Ward could not scan the whole prompt ({}).", failures.join("; ")));
        }
        found.sort_by(|left, right| (&left.file, left.line, left.column, &left.rule_id).cmp(&(&right.file, right.line, right.column, &right.rule_id)));
        log::info!("event=prompt-scan files={} findings={}", attached.files.len(), found.len());
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::Severity;
    use ward_analysis_engine::domain::regex::JavaRegex;

    fn rules() -> Vec<SecretRule> {
        let rule = |id: &str, pattern: &str, path: Option<&str>| SecretRule { id: id.to_owned(), regex: JavaRegex::new(pattern).ok(), path: path.and_then(|text| JavaRegex::new(text).ok()), keywords: Vec::new(), entropy: None, secret_group: 0, multiline: false, allowlists: Vec::new(), message: String::new(), severity: Severity::Error };
        vec![rule("ward:secrets/token", "TOKEN-[0-9]{4}", None), rule("ward:secrets/in-env", "TOKEN-[0-9]{4}", Some(r"\.env$"))]
    }

    fn attached(files: &[(&str, &str)]) -> ScanInput {
        ScanInput { files: files.iter().map(|(path, text)| TextFile { path: (*path).to_owned(), text: (*text).to_owned() }).collect(), errors: Vec::new(), too_large: Vec::new() }
    }

    #[test]
    fn the_message_comes_first_without_a_path_and_a_path_rule_skips_it() {
        let rules = rules();
        let scan = PromptScan { rules: &rules, global: &[] };
        let input = PromptInput::message("use TOKEN-1234 please");
        let found = scan.scan(&input, &attached(&[("a/.env", "x\n  TOKEN-9999"), ("b.txt", "clean")])).expect("scans");
        let shape: Vec<(Option<&str>, &str, u32, u32)> = found.iter().map(|hit| (hit.file.as_deref(), hit.rule_id.as_str(), hit.line, hit.column)).collect();
        assert_eq!(shape, [(None, "ward:secrets/token", 1, 5), (Some("a/.env"), "ward:secrets/in-env", 2, 3), (Some("a/.env"), "ward:secrets/token", 2, 3)]);
    }

    #[test]
    fn a_prompt_not_scanned_completely_is_an_error_without_its_text() {
        let rules = rules();
        let scan = PromptScan { rules: &rules, global: &[] };
        let broken = ScanInput { errors: vec!["x.txt: the file could not be read".to_owned()], too_large: vec!["big.bin".to_owned()], ..attached(&[]) };
        let error = scan.scan(&PromptInput::message("TOKEN-1234"), &broken).unwrap_err();
        assert_eq!(error, "Ward could not scan the whole prompt (x.txt: the file could not be read; no rule in big.bin).");
        assert!(!error.contains("TOKEN"));
    }
}
