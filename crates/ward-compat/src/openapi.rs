//! The OpenAPI side of the live parity runs: the binary's `openapi-lint` and `openapi-diff`
//! checks on a fixture, read as the lines the parity reports use.

use crate::process::{Env, Run, exec};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const SPEC: &str = "api.yaml";

/// The `ward:openapi/<name>` id of a rule, as `include` names it: `openapi.<name>`.
pub fn include_name(rule_id: &str) -> String {
    rule_id.trim_start_matches("ward:").replace('/', ".")
}

/// `line:column` of a finding, `0:0` when it has no position.
fn position(finding: &Value) -> String {
    let number = |key: &str| finding.get(key).and_then(Value::as_u64).unwrap_or(0);
    format!("{}:{}", number("line"), number("column"))
}

/// The `METHOD /path` that starts the message of an operation finding, as `METHOD<TAB>/path`;
/// empty parts when the message does not start so.
pub fn operation_of(message: &str) -> (String, String) {
    let Some((method, rest)) = message.split_once(' ') else { return (String::new(), String::new()) };
    let Some((path, _)) = rest.split_once(": ") else { return (String::new(), String::new()) };
    let is_method = !method.is_empty() && method.chars().all(|c| c.is_ascii_uppercase());
    if is_method && path.starts_with('/') && !path.contains(char::is_whitespace) {
        (method.to_owned(), path.to_owned())
    } else {
        (String::new(), String::new())
    }
}

/// A scratch project that holds one spec and one check.
struct Scratch(PathBuf);

impl Scratch {
    fn new(kind: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("ward-openapi-{kind}-{}-{:x}", std::process::id(), std::ptr::addr_of!(kind) as usize));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch project");
        Scratch(dir)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).expect("write a scratch file");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The findings of the one check `gate`; fails, with the binary's output, when the check did not
/// run to a result, which is how a part that is not ported shows.
fn findings(ward: &Path, project: &Path, gate: &str) -> Vec<Value> {
    let root = project.to_string_lossy().into_owned();
    let args = ["check", "--format", "json", "--max-findings", "0", "--severity", "info", "-C", &root];
    let run: Run = exec(ward, &args, project, &Env::new());
    let document: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|e| panic!("not JSON ({e}) in {root}:\n{}\n{}", run.stdout, run.stderr));
    let checks = document["checks"].as_array().unwrap_or_else(|| panic!("no checks in {root}:\n{}", run.stdout));
    assert_eq!(checks.len(), 1, "checks of the binary in {root}:\n{}", run.stdout);
    assert_eq!(checks[0]["name"], gate);
    let status = checks[0]["status"].as_str().unwrap_or("");
    assert!(["PASSED", "FAILED"].contains(&status), "status of {gate} in {root}:\n{}", run.stdout);
    checks[0]["findings"].as_array().cloned().unwrap_or_default()
}

/// One `line:column<TAB>message` for each finding of `rule_id` when the binary lints `file` with
/// only that rule selected.
pub fn lint(ward: &Path, rule_id: &str, file: &Path) -> Vec<String> {
    let project = Scratch::new("lint");
    fs::copy(file, project.0.join(SPEC)).expect("copy the spec");
    project.write("ward-rules.toml", &format!("version = 1\n\n[select]\npreset = \"none\"\nlanguages = [\"openapi\"]\ninclude = [\"{}\"]\n", include_name(rule_id)));
    project.write("ward.toml", &format!("version = 2\n\n[checks.openapi-lint]\nenabled = true\nuses = \"openapi-lint\"\nspec = \"{SPEC}\"\nrules-file = \"ward-rules.toml\"\n"));
    findings(ward, &project.0, "openapi-lint")
        .iter()
        .filter(|finding| finding["rule"] == rule_id)
        .map(|finding| format!("{}\t{}", position(finding), finding["message"].as_str().unwrap_or("")))
        .collect()
}

/// The findings of the `openapi-diff` check when `base.yaml` is the last commit and `revision` the
/// working tree, as `id<TAB>method<TAB>path`; method and path are empty for a finding that is not
/// about an operation.
pub fn breaking(ward: &Path, directory: &Path, revision: &str) -> Vec<String> {
    let project = Scratch::new("diff");
    fs::copy(directory.join("base.yaml"), project.0.join(SPEC)).expect("copy the base");
    project.write("ward.toml", &format!("version = 2\n\n[checks.openapi-diff]\nenabled = true\nuses = \"openapi-diff\"\nspec = \"{SPEC}\"\n"));
    for args in [vec!["init", "-q"], vec!["add", "-A"], vec!["-c", "user.name=ward", "-c", "user.email=ward@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]] {
        let run = exec(Path::new("git"), &args, &project.0, &Env::new());
        assert_eq!(run.status, 0, "git {args:?}\n{}", run.output());
    }
    fs::copy(directory.join(revision), project.0.join(SPEC)).expect("copy the revision");
    findings(ward, &project.0, "openapi-diff")
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().unwrap_or("");
            let (method, path) = operation_of(finding["message"].as_str().unwrap_or(""));
            format!("{}\t{method}\t{path}", rule.strip_prefix("ward:openapi/").unwrap_or(rule))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_id_becomes_the_name_a_rules_file_includes() {
        assert_eq!(include_name("ward:openapi/array-items"), "openapi.array-items");
    }

    #[test]
    fn the_operation_comes_from_the_start_of_the_message() {
        assert_eq!(operation_of("GET /pets/{id}: response removed"), ("GET".to_owned(), "/pets/{id}".to_owned()));
        assert_eq!(operation_of("The info block changed"), (String::new(), String::new()));
        assert_eq!(operation_of("get /pets: x"), (String::new(), String::new()));
    }

    #[test]
    fn a_missing_position_reads_as_zero() {
        assert_eq!(position(&serde_json::json!({"line": 3, "column": 5})), "3:5");
        assert_eq!(position(&serde_json::json!({})), "0:0");
    }
}
