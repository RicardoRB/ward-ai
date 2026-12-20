//! The OpenAPI side of the live parity runs: the binary's `openapi-lint` and `openapi-diff`
//! checks on a fixture, read as the lines the parity reports use.

use crate::at;
use crate::process::{Env, Run, exec};
use serde_json::Value;
use std::fs;
use std::io;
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
    fn new(kind: &str) -> io::Result<Scratch> {
        let dir = std::env::temp_dir().join(format!("ward-openapi-{kind}-{}-{:x}", std::process::id(), std::ptr::addr_of!(kind) as usize));
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        }
        fs::create_dir_all(&dir).map_err(|e| at(&dir, &e))?;
        Ok(Scratch(dir))
    }

    fn write(&self, name: &str, text: &str) -> io::Result<()> {
        let file = self.0.join(name);
        fs::write(&file, text).map_err(|e| at(&file, &e))
    }

    fn copy_spec(&self, from: &Path) -> io::Result<()> {
        let to = self.0.join(SPEC);
        fs::copy(from, to).map(drop).map_err(|e| at(from, &e))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::debug!("event=scratch-clean result=failed error={error}");
        }
    }
}

/// The findings of the one check `gate`; fails, with the binary's output, when the check did not
/// run to a result, which is how a part that is not ported shows.
fn findings(ward: &Path, project: &Path, gate: &str) -> io::Result<Vec<Value>> {
    let root = project.to_string_lossy().into_owned();
    let args = ["check", "--format", "json", "--max-findings", "0", "--severity", "info", "-C", &root];
    let run: Run = exec(ward, &args, project, &Env::new())?;
    let failure = |what: String| io::Error::other(format!("{what} in {root}:\n{}\n{}", run.stdout, run.stderr));
    let document: Value = serde_json::from_str(&run.stdout).map_err(|e| failure(format!("not JSON ({e})")))?;
    let checks = document["checks"].as_array().ok_or_else(|| failure("no checks".to_owned()))?;
    let [check] = checks.as_slice() else { return Err(failure(format!("{} checks of the binary instead of one", checks.len()))) };
    if check["name"] != gate {
        return Err(failure(format!("the check is {}, not {gate}", check["name"])));
    }
    let status = check["status"].as_str().unwrap_or("");
    if !["PASSED", "FAILED"].contains(&status) {
        return Err(failure(format!("status of {gate} is {status:?}")));
    }
    Ok(check["findings"].as_array().cloned().unwrap_or_default())
}

/// One `line:column<TAB>message` for each finding of `rule_id` when the binary lints `file` with
/// only that rule selected.
///
/// # Errors
/// When the scratch project cannot be written or the check did not run to a result.
pub fn lint(ward: &Path, rule_id: &str, file: &Path) -> io::Result<Vec<String>> {
    let project = Scratch::new("lint")?;
    project.copy_spec(file)?;
    project.write("ward-rules.toml", &format!("version = 1\n\n[select]\npreset = \"none\"\nlanguages = [\"openapi\"]\ninclude = [\"{}\"]\n", include_name(rule_id)))?;
    project.write("ward.toml", &format!("version = 2\n\n[checks.openapi-lint]\nenabled = true\nuses = \"openapi-lint\"\nspec = \"{SPEC}\"\nrules-file = \"ward-rules.toml\"\n"))?;
    let found = findings(ward, &project.0, "openapi-lint")?;
    Ok(found
        .iter()
        .filter(|finding| finding["rule"] == rule_id)
        .map(|finding| format!("{}\t{}", position(finding), finding["message"].as_str().unwrap_or("")))
        .collect())
}

/// The findings of the `openapi-diff` check, as `id<TAB>method<TAB>path`.
///
/// `base.yaml` is the last commit and `revision` the working tree; method and path are empty for a
/// finding that is not about an operation.
///
/// # Errors
/// When the scratch project cannot be written, git fails or the check did not run to a result.
pub fn breaking(ward: &Path, directory: &Path, revision: &str) -> io::Result<Vec<String>> {
    let project = Scratch::new("diff")?;
    project.copy_spec(&directory.join("base.yaml"))?;
    project.write("ward.toml", &format!("version = 2\n\n[checks.openapi-diff]\nenabled = true\nuses = \"openapi-diff\"\nspec = \"{SPEC}\"\n"))?;
    for args in [vec!["init", "-q"], vec!["add", "-A"], vec!["-c", "user.name=ward", "-c", "user.email=ward@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]] {
        let run = exec(Path::new("git"), &args, &project.0, &Env::new())?;
        if run.status != 0 {
            return Err(io::Error::other(format!("git {args:?}\n{}", run.output())));
        }
    }
    project.copy_spec(&directory.join(revision))?;
    let found = findings(ward, &project.0, "openapi-diff")?;
    Ok(found
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().unwrap_or("");
            let (method, path) = operation_of(finding["message"].as_str().unwrap_or(""));
            format!("{}\t{method}\t{path}", rule.strip_prefix("ward:openapi/").unwrap_or(rule))
        })
        .collect())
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
