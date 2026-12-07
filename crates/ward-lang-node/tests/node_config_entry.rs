//! A tool config file that only a script, a gate command or its tool's convention names.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectFiles;
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::project::unused_exports::UnusedExportCheck;
use ward_lang_node::domain::checks::project::unused_files::UnusedFileCheck;

const CONFIG: &str = ".dependency-cruiser.mjs";
const PACKAGE: &str = "package.json";
const WARD: &str = "ward.toml";
const LISTED: &str = r#"{"name":"app","devDependencies":{"dependency-cruiser":"^16.0.0"}}"#;
const UNLISTED: &str = r#"{"name":"app"}"#;

fn trees() -> BTreeMap<String, SyntaxNode> {
    [("src/index.ts", "export const a = 1;"), (CONFIG, "export default {};")]
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("unit");
            ((*path).to_owned(), TypeScriptFrontend.parse(&unit).tree)
        })
        .collect()
}

fn files(manifests: &[(&str, &str)]) -> ProjectFiles {
    ProjectFiles::new(manifests.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
}

fn unused_files(manifests: &[(&str, &str)]) -> Vec<String> {
    let check = UnusedFileCheck::new("unused".to_owned());
    check.project_with_files(&trees(), &files(manifests)).into_iter().map(|m| m.path).collect()
}

fn unused_exports(manifests: &[(&str, &str)]) -> Vec<String> {
    let check = UnusedExportCheck::new("unused {value}".to_owned(), false);
    check
        .project_with_files(&trees(), &files(manifests))
        .into_iter()
        .map(|m| m.path)
        .filter(|path| path == CONFIG)
        .collect()
}

fn deps_script(command: &str) -> String {
    format!(r#"{{"scripts":{{"deps":"{command}"}}}}"#)
}

#[test]
fn a_gate_command_that_names_the_config_makes_it_an_entry() {
    let ward = format!("[checks.depcruise]\ncommand = \"pnpm exec depcruise . --config {CONFIG}\"\n");
    let manifests = [(PACKAGE, UNLISTED), (WARD, ward.as_str())];
    assert!(unused_files(&manifests).is_empty());
    assert!(unused_exports(&manifests).is_empty());
}

#[test]
fn a_script_that_names_the_config_after_a_flag_or_an_equals_sign_makes_it_an_entry() {
    let flag = deps_script(&format!(r#"depcruise src --config \"./{CONFIG}\""#));
    let equals = deps_script(&format!("depcruise src --config={CONFIG}"));
    assert!(unused_files(&[(PACKAGE, flag.as_str())]).is_empty());
    assert!(unused_files(&[(PACKAGE, equals.as_str())]).is_empty());
}

#[test]
fn a_workspace_script_names_a_config_of_the_root_through_parent_folders() {
    let script = deps_script(&format!("depcruise src --config ../../{CONFIG}"));
    assert!(unused_files(&[("packages/web/package.json", script.as_str())]).is_empty());
}

#[test]
fn the_tools_convention_makes_its_config_an_entry_when_the_tool_is_listed() {
    assert!(unused_files(&[(PACKAGE, LISTED)]).is_empty());
    assert!(unused_exports(&[(PACKAGE, LISTED)]).is_empty());
}

#[test]
fn a_script_that_runs_the_tool_makes_its_config_an_entry_even_when_the_tool_is_not_listed() {
    let script = deps_script("depcruise src");
    assert!(unused_files(&[(PACKAGE, script.as_str())]).is_empty());
}

#[test]
fn the_same_file_with_no_tool_anywhere_is_still_unused_with_an_unused_export() {
    let manifests = [
        (PACKAGE, r#"{"scripts":{"build":"tsc"}}"#),
        (WARD, "[checks.build]\ncommand = \"tsc\"\n"),
    ];
    assert_eq!(unused_files(&manifests), [CONFIG]);
    assert_eq!(unused_exports(&manifests), [CONFIG]);
}

#[test]
fn a_config_named_by_nothing_and_another_tools_script_stay_unused() {
    let package =
        r#"{"devDependencies":{"eslint":"^9"},"scripts":{"x":"eslint . --config other.mjs"}}"#;
    assert_eq!(unused_files(&[(PACKAGE, package)]), [CONFIG]);
}
