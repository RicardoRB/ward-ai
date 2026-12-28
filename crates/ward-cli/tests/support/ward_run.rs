//! Runs `ward check` on a test project and reads its JSON report.

use std::path::Path;
use std::process::Command;

/// The stdout and stderr of `ward <global> check --format json --max-findings 0` in `dir`.
pub fn run_check(dir: &Path, global: &[&str]) -> (String, String) {
    run_check_with(dir, global, &[])
}

/// [`run_check`] with more `options` of `check`.
pub fn run_check_with(dir: &Path, global: &[&str], options: &[&str]) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ward"))
        .args(global)
        .args(["check", "--format", "json", "--max-findings", "0"])
        .args(options)
        .current_dir(dir)
        .env_remove("WARD_JOBS")
        .output()
        .expect("run ward");
    (String::from_utf8(out.stdout).expect("utf-8"), String::from_utf8(out.stderr).expect("utf-8"))
}

/// The JSON report in `stdout`; `stderr` is named when it is not JSON.
pub fn parse_report(stdout: &str, stderr: &str) -> serde_json::Value {
    serde_json::from_str(stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{stderr}"))
}
