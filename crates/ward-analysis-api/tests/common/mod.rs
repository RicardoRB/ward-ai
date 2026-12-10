//! Reads the `.scenarios` and `.golden` files that the Java `GoldenDumpTest` shares with Rust.
#![allow(dead_code, reason = "each test file uses a part of this module")]

use std::fs;
use std::path::PathBuf;

/// `(name, text)` of each `== name` section of a file under `tests/golden`, in file order.
pub fn sections(file: &str) -> Vec<(String, Vec<String>)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(file);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            found.push((name.to_owned(), Vec::new()));
        } else if let Some(last) = found.last_mut().filter(|_| is_script(line)) {
            last.1.push(line.to_owned());
        }
    }
    found
}

fn is_script(line: &str) -> bool {
    !line.trim().is_empty() && !line.starts_with('#')
}

/// Runs `script` over every scenario and compares its text with the Java golden of the same name.
pub fn check(name: &str, script: fn(&[String]) -> String) {
    let scenarios = sections(&format!("{name}.scenarios"));
    let goldens = sections(&format!("{name}.golden"));
    assert_eq!(
        scenarios.iter().map(|s| &s.0).collect::<Vec<_>>(),
        goldens.iter().map(|s| &s.0).collect::<Vec<_>>(),
        "the golden file was not written from the scenarios: run GoldenDumpTest"
    );
    for ((scenario, lines), (_, expected)) in scenarios.iter().zip(&goldens) {
        let got = script(lines);
        let want = format!("{}\n", expected.join("\n"));
        assert_eq!(got, want, "scenario {scenario}");
    }
}
