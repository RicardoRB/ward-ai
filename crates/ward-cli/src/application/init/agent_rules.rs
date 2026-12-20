//! The `AGENTS.md` section `ward init --agent-rules` writes: the limits the selected gates enforce,
//! so coding agents meet them before the first check instead of after it fails.

use crate::domain::init::{GateOption, OwnedSection, Preset};
use crate::domain::project::{Framework, Language, Project, TaskRunner, Toolchain};

const BEGIN: &str = "<!-- ward-owned: agent-rules v1 begin -->";
const END: &str = "<!-- ward-owned: agent-rules v1 end -->";
/// The line coverage percent that the strict and the standard Python presets require.
const STRICT_LINE_COVERAGE: u32 = 85;
const STANDARD_LINE_COVERAGE: u32 = 80;
const NEW_TESTS: &str = "New code needs tests that assert behavior.";

/// The section for `gates`; `owned` holds the rule files the user owns, relative to the root.
pub fn section(project: &Project, gates: &[GateOption], preset: Option<Preset>, owned: &[String]) -> OwnedSection {
    let ids: Vec<&str> = gates.iter().map(|gate| gate.id.as_str()).collect();
    let preset_id = preset.unwrap_or(Preset::Standard).id();
    let listed = ids.iter().map(|id| format!("`{id}`")).collect::<Vec<_>>().join(", ");
    let mut lines = vec![
        "## Ward quality gates".to_owned(),
        String::new(),
        format!("`ward.toml` defines the checks: {listed}."),
        String::new(),
        "- Fix the cause of every finding. Do not add suppressions or exclusions, disable rules, or lower thresholds to make a gate pass.".to_owned(),
        "- Run `ward check` after changes and `ward check --profile ci` before finishing.".to_owned(),
    ];
    // Only the JVM coverage check reads JaCoCo; the other toolchains state their own minimums.
    if let Some(preset) = preset.filter(|_| project.build_tool.toolchain() == Toolchain::Jvm) {
        lines.extend(jvm_limits(&ids, preset));
    }
    for (language, name) in [(Language::Java, "Java"), (Language::Python, "Python")] {
        if project.languages.contains(&language) {
            lines.push(format!("- {name}: the `ward` check applies the Ward {preset_id} rules selected in `ward-rules.toml`; fix each finding at its cause."));
        }
    }
    lines.push("- Architecture: `ward:architecture/layers` enforces the layer boundaries in `ward.toml`; do not remove them or add exemptions.".to_owned());
    lines.push("- Architecture: when `ward.toml` configures `[checks.ward.cycles]` or `[[checks.ward.independence]]`, `ward:architecture/cycles` and `ward:architecture/independence` enforce them; do not remove them or add exemptions.".to_owned());
    if ids.contains(&"crap") {
        lines.push("- CRAP (`crap`): split or test every function the check reports; never raise `max` or exclude files to pass it.".to_owned());
    }
    if ids.contains(&"ward-format") {
        lines.push("- Format: `ward-format` must pass; format edited files with `ward format`, whose layout comes from `.editorconfig`.".to_owned());
    }
    match project.build_tool.toolchain() {
        Toolchain::Python => lines.extend(python(project, gates, preset)),
        Toolchain::Node => lines.extend(node(project, gates, preset, owned)),
        _ => {}
    }
    lines.extend(rows(gates, rust_row));
    lines.extend(swift(gates, preset_id));
    // Node projects keep blank lines around the markers, as their Markdown did under Prettier.
    let padding = if project.build_tool.toolchain() == Toolchain::Node { "\n" } else { "" };
    OwnedSection { file: project.root.join("AGENTS.md"), begin: BEGIN.to_owned(), end: END.to_owned(), body: format!("{padding}{}\n{padding}", lines.join("\n")), whole_file: false }
}

/// One line per gate that has a row, with `{command}` replaced by the gate's command.
fn rows(gates: &[GateOption], row: impl Fn(&str) -> Option<String>) -> Vec<String> {
    gates.iter().filter_map(|gate| Some(row(&gate.id)?.replace("{command}", &gate.command.join(" ")))).collect()
}

fn jvm_limits(ids: &[&str], preset: Preset) -> Vec<String> {
    let strict = Preset::strict_gates(Some(preset));
    let coverage = if strict { "branch at least 75%, line at least 85%" } else { "line at least 70%" };
    let mut lines = Vec::new();
    if ids.contains(&"coverage") {
        lines.push(format!("- Coverage (JaCoCo): {coverage}, set in `ward.toml` and checked from the JaCoCo XML report. {NEW_TESTS}"));
    }
    if strict && ids.contains(&"mutation") {
        lines.push("- Mutation (PIT): at least 60% of mutants killed.".to_owned());
    }
    if ids.contains(&"build-policy") {
        lines.push("- Build policy: plugin versions pinned, no dynamic versions, a minimum build tool version and no duplicate dependency declarations; on Maven also one version of each dependency and none below a version a dependency requests (ward:build rules).".to_owned());
    }
    lines
}

fn python(project: &Project, gates: &[GateOption], preset: Option<Preset>) -> Vec<String> {
    let strict = Preset::strict_gates(preset);
    let branches = if strict { " and 75% branch" } else { "" };
    let minimum = if strict { STRICT_LINE_COVERAGE } else { STANDARD_LINE_COVERAGE };
    let mut lines = rows(gates, |id| match id {
        "django-check" => Some("- Django: `{command}` must report no issues; fix the settings or model that fails.".to_owned()),
        "mypy" => Some("- mypy: `{command}` must report no errors. Fix the types; do not add `# type: ignore` comments.".to_owned()),
        "pytest" => Some(format!("- Tests (pytest under coverage): `{{command}}`. {NEW_TESTS}")),
        "coverage" => Some(format!("- Coverage: `{{command}}` writes the lcov report that Ward checks against the {minimum}% line{branches} coverage minimum in `ward.toml`; do not lower it.")),
        "mutmut" => Some("- Mutation testing (mutmut): `{command}` in `ci` must score at least 60%; kill the surviving mutants with tests, do not weaken the code under test.".to_owned()),
        _ => None,
    });
    match project.framework {
        Framework::FastApi if gates.iter().any(|gate| gate.id.starts_with("openapi")) => lines.push("- FastAPI: after a route change, re-export openapi.json and commit it; the openapi gates compare it with the baseline.".to_owned()),
        Framework::Flask => lines.push("- Flask: the app is built by `create_app`; keep it importable, since the pytest-flask fixtures load it.".to_owned()),
        _ => {}
    }
    lines
}

fn node(project: &Project, gates: &[GateOption], preset: Option<Preset>, owned: &[String]) -> Vec<String> {
    let strict = Preset::strict_gates(preset);
    let bun = gates.iter().any(|gate| gate.id == "bun-test");
    let coverage = format!("at least {}% line{} coverage", if strict { 85 } else { 70 }, if strict && !bun { " and 75% branch" } else { "" });
    let own_stryker = owned.iter().any(|file| file.starts_with("stryker.") || file.starts_with(".stryker."));
    let stryker = if preset.is_some() && strict && !own_stryker { ", with a mutation score of at least 60% set in `stryker.config.mjs`" } else { "" };
    let preset_id = preset.unwrap_or(Preset::Standard).id();
    let mut lines = Vec::new();
    if project.task_runner == TaskRunner::Turbo {
        lines.push("- This is a Turborepo workspace. Run the gates through `ward check`, not per package: each gate runs the workspace runner for every package, and a package script exists only so the runner can run it.".to_owned());
    }
    lines.push(format!("- TypeScript and JavaScript: the `ward` check applies the Ward {preset_id} rules selected in `ward-rules.toml`; fix each finding at its cause."));
    // 0.12.x ends the test rows with two periods.
    lines.extend(rows(gates, |id| match id {
        "tsc" => Some("- TypeScript compiler: `{command}` must report no errors.".to_owned()),
        "vitest" => Some(format!("- Tests (Vitest): `{{command}}`.. {NEW_TESTS}")),
        "jest" => Some(format!("- Tests (Jest): `{{command}}`.. {NEW_TESTS}")),
        "bun-test" => Some(format!("- Tests (Bun): `{{command}}`.. {NEW_TESTS}")),
        "coverage" => Some(format!("- Coverage: the `coverage` check reads `coverage/lcov.info` and requires {coverage}, set in `ward.toml`.")),
        "stryker" => Some(format!("- Mutation testing (Stryker): `{{command}}` in `ci`{stryker}.")),
        _ => None,
    }));
    lines
}

fn rust_row(id: &str) -> Option<String> {
    Some(match id {
        "cargo-test" => format!("- Tests: `{{command}}`. {NEW_TESTS}"),
        // 0.12.x applies the Rust rows to every toolchain, so any coverage gate gets this line.
        "coverage" => "- Coverage: `{command}` writes the lcov report that Ward checks against the minimum in `ward.toml`. Add tests for new code; do not lower the minimum.".to_owned(),
        "cargo-mutants" => "- Mutation testing: `{command}` must leave no surviving mutants above the allowed share. Make the tests assert results, not only run the code.".to_owned(),
        _ => return None,
    })
}

fn swift(gates: &[GateOption], preset_id: &str) -> Vec<String> {
    let lines: Vec<String> = gates
        .iter()
        .filter_map(|gate| {
            let template = match gate.id.as_str() {
                "swift-build" => "- Swift build: `{command}` must succeed{warnings}.".to_owned(),
                "swift-test" => format!("- Swift tests: `{{command}}`{{warnings}}. {NEW_TESTS}"),
                "xcodebuild-test" => "- Xcode tests: `{command}` must pass on the platform in `ward.toml`{warnings}.".to_owned(),
                "swift-coverage" => "- Coverage: `{command}` must meet the {minimum}% minimum of line coverage; do not lower it.".to_owned(),
                _ => return None,
            };
            let warnings = if gate.command.iter().any(|part| part == "-warnings-as-errors" || part == "SWIFT_TREAT_WARNINGS_AS_ERRORS=YES") { "; warnings are errors" } else { "" };
            let minimum = gate.settings.iter().find(|(key, _)| key == "minimum").map_or("", |(_, value)| value.as_str());
            Some(template.replace("{command}", &gate.command.join(" ")).replace("{minimum}", minimum).replace("{warnings}", warnings))
        })
        .collect();
    if lines.is_empty() {
        return lines;
    }
    std::iter::once(format!("- Swift: the `ward` check applies the Ward {preset_id} rules selected in `ward-rules.toml`; fix each finding at its cause.")).chain(lines).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::BuildTool;
    use std::path::PathBuf;

    fn gate(id: &str) -> GateOption {
        GateOption { command: vec!["run".to_owned(), id.to_owned()], ..GateOption::native(id, "") }
    }

    fn body(language: Language, tool: BuildTool, ids: &[&str], preset: Option<Preset>, owned: &[String]) -> String {
        let project = Project::new(PathBuf::from("/p"), language, tool, Framework::None);
        let gates: Vec<GateOption> = ids.iter().map(|id| gate(id)).collect();
        section(&project, &gates, preset, owned).body
    }

    #[test]
    fn a_strict_node_project_states_its_coverage_and_mutation_limits() {
        let text = body(Language::TypeScript, BuildTool::Npm, &["tsc", "vitest", "coverage", "stryker"], Some(Preset::Strict), &[]);
        assert!(text.contains("- TypeScript compiler: `run tsc` must report no errors."));
        assert!(text.contains("- Tests (Vitest): `run vitest`.. "));
        assert!(text.contains("requires at least 85% line and 75% branch coverage"));
        assert!(text.contains("with a mutation score of at least 60% set in `stryker.config.mjs`"));
    }

    #[test]
    fn a_node_project_with_its_own_stryker_file_and_bun_states_no_branch_minimum() {
        let owned = ["stryker.config.json".to_owned()];
        let text = body(Language::JavaScript, BuildTool::Bun, &["bun-test", "jest", "coverage", "stryker"], Some(Preset::Strict), &owned);
        assert!(text.contains("- Tests (Bun): `run bun-test`.. "));
        assert!(text.contains("- Tests (Jest): `run jest`.. "));
        assert!(text.contains("requires at least 85% line coverage"));
        assert!(!text.contains("stryker.config.mjs"));
    }

    #[test]
    fn a_jvm_project_states_coverage_mutation_and_build_policy_for_its_preset() {
        let strict = body(Language::Java, BuildTool::Maven, &["coverage", "mutation", "build-policy", "crap"], Some(Preset::Strict), &[]);
        assert!(strict.contains("branch at least 75%, line at least 85%"));
        assert!(strict.contains("- Mutation (PIT): at least 60% of mutants killed."));
        assert!(strict.contains("- Build policy: plugin versions pinned"));
        assert!(strict.contains("- CRAP (`crap`)"));
        let standard = body(Language::Java, BuildTool::Maven, &["coverage", "mutation"], Some(Preset::Standard), &[]);
        assert!(standard.contains("line at least 70%") && !standard.contains("Mutation (PIT)"));
    }

    #[test]
    fn a_rust_project_gets_a_row_for_each_gate_it_runs() {
        let text = body(Language::Rust, BuildTool::Cargo, &["cargo-test", "coverage", "cargo-mutants", "ward-format"], None, &[]);
        for row in ["- Tests: `run cargo-test`.", "- Coverage: `run coverage` writes", "- Mutation testing: `run cargo-mutants`", "- Format: `ward-format`"] {
            assert!(text.contains(row), "missing {row}");
        }
    }
}
