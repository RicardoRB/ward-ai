//! The taint rules over build scripts and test code (#1072).
use crate::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_rust::application::checks::rust_providers;

const TAINT_IDS: [&str; 3] = ["ward:rust/sql-injection", "ward:rust/command-injection", "ward:rust/path-injection"];

fn lines(path: &str, text: &str) -> Vec<usize> {
    lines_of(&TAINT_IDS, path, text)
}

fn lines_of(ids: &[&str], path: &str, text: &str) -> Vec<usize> {
    let selected: Vec<_> = rules().into_iter().filter(|rule| ids.contains(&rule.id())).collect();
    assert_eq!(selected.len(), ids.len());
    let (engine, frontends) = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let unit = SourceUnit::new(path, AnalysisLanguage::Rust, text).expect("unit");
    engine.run(&[unit], &frontends, &selected).findings().iter().filter_map(|f| f.line()).collect()
}

const SCRIPT: &str = r#"use std::path::PathBuf;
use std::process::Command;

fn main() {
    let rustc = std::env::var_os("RUSTC").unwrap();
    Command::new(rustc).arg("-vV").output().unwrap();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("version.rs"), "").unwrap();
    let tool = std::env::var("CUSTOM_TOOL").unwrap();
    Command::new(tool).output().unwrap();
}
"#;

#[test]
fn the_variables_cargo_sets_for_a_build_script_are_not_input() {
    assert_eq!(lines("crates/app/build.rs", SCRIPT), [10]);
    // The path an own binary or script gets from its environment is its starter's, so path injection shows it only at "possible".
    assert_eq!(lines("src/main.rs", SCRIPT), [6, 10]);
}

#[test]
fn test_code_is_exempt_from_the_command_and_path_injection_rules() {
    let library = "use std::process::Command;\npub fn f() { let t = std::env::var(\"T\").unwrap(); Command::new(t).output().unwrap(); }\n";
    assert_eq!(lines("src/lib.rs", library), [2]);
    assert!(lines("tests/e2e.rs", library).is_empty());
    let module = format!("#[cfg(test)]\nmod t {{\n{library}}}\n");
    assert!(lines("src/lib.rs", &module).is_empty());
}

#[test]
fn test_code_is_exempt_from_the_unsafe_code_and_mem_forget_rules() {
    let ids = ["ward:rust/unsafe-code", "ward:rust/mem-forget"];
    let library = "pub fn f(p: *const i32, v: String) -> i32 {\n    std::mem::forget(v);\n    unsafe { *p }\n}\n";
    assert_eq!(lines_of(&ids, "src/lib.rs", library), [2, 3]);
    assert!(lines_of(&ids, "tests/e2e.rs", library).is_empty());
    let module = format!("#[cfg(test)]\nmod t {{\n{library}}}\n");
    assert!(lines_of(&ids, "src/lib.rs", &module).is_empty());
}
