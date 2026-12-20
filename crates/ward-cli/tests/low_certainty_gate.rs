//! A finding of low certainty never fails a gate, whatever its severity (#1349): a rule that
//! matches a shape it cannot prove wrong reports `low`, and only high-certainty findings count
//! toward the verdict. Runs the real binary on a small Cargo project.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// `Option::is_some` after a `get`: severity `error`, certainty `low` (the receiver may not be a map).
const LIBRARY: &str = "use std::collections::HashMap;\n\npub fn has(map: &HashMap<String, u32>, key: &str) -> bool {\n    map.get(key).is_some()\n}\n";

struct Project(PathBuf);

impl Project {
    /// A Cargo project with the one library file and a `ward` check that selects one rule.
    fn with_gate(fail_on: Option<&str>) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-low-certainty-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(dir.join("src")).expect("create");
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").expect("manifest");
        fs::write(dir.join("src/lib.rs"), LIBRARY).expect("source");
        let level = fail_on.map_or_else(String::new, |level| format!("fail-on = \"{level}\"\n"));
        let toml = format!("version = 2\n\n[checks.ward]\nenabled = true\nuses = \"ward\"\nprofiles = [\"default\"]\nrules-file = \"ward-rules.toml\"\n{level}");
        fs::write(dir.join("ward.toml"), toml).expect("ward.toml");
        let rules = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"rust.unnecessary-get-then-check\"]\n";
        fs::write(dir.join("ward-rules.toml"), rules).expect("ward-rules.toml");
        Project(dir)
    }

    fn check_json(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ward"))
            .args(["check", "--format", "json"])
            .current_dir(&self.0)
            .env_remove("WARD_JOBS")
            .output()
            .expect("run ward")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_gate_passes_with_the_low_error_finding(project: &Project) {
    let out = project.check_json();
    let json = String::from_utf8(out.stdout.clone()).expect("utf-8 stdout");
    assert_eq!(out.status.code(), Some(0), "{json}\n{}", String::from_utf8_lossy(&out.stderr));
    assert!(json.contains("\"name\":\"ward\"") && json.contains("\"status\":\"PASSED\""), "{json}");
    assert!(json.contains("ward:rust/unnecessary-get-then-check"), "the finding is still reported: {json}");
    assert!(json.contains("\"confidence\":\"low\""), "{json}");
    assert!(json.contains("\"severity\":\"error\""), "{json}");
}

#[test]
fn given_only_low_certainty_error_findings_when_the_gate_runs_then_it_passes_and_the_finding_is_reported() {
    assert_gate_passes_with_the_low_error_finding(&Project::with_gate(None));
}

#[test]
fn given_only_low_certainty_error_findings_when_the_gate_fails_on_warning_then_it_still_passes() {
    assert_gate_passes_with_the_low_error_finding(&Project::with_gate(Some("warning")));
}
