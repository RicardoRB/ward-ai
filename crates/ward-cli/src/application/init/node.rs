//! The gates init offers a TypeScript or JavaScript package and the presets that select them. Each
//! tool runs as a local dev dependency through the project's package manager.

use crate::domain::init::{GateOption, PackageManifest, Preset, ToolchainSetup};
use crate::domain::project::{BuildTool, Framework, Language, Project};

pub const VITEST: &str = "vitest";
pub const JEST: &str = "jest";
pub const BUN_TEST: &str = "bun-test";
pub const NG_TEST: &str = "ng-test";
const STRYKER: &str = "stryker";
const COVERAGE: &str = "coverage";
const STRICT_LINES: u32 = 85;
const STANDARD_LINES: u32 = 70;
const STRICT_BRANCHES: u32 = 75;

/// The test runner gate: a declared runner is reused. Angular gets `ng test` unless it declares
/// Jest, since the Vitest its scaffold adds is not a choice; Bun has its own; others get Vitest.
pub fn test_gate(project: &Project, manifest: &PackageManifest) -> &'static str {
    if project.framework == Framework::Angular {
        return if manifest.declares(JEST) { JEST } else { NG_TEST };
    }
    if manifest.declares(VITEST) {
        VITEST
    } else if manifest.declares(JEST) {
        JEST
    } else if project.build_tool == BuildTool::Bun {
        BUN_TEST
    } else {
        VITEST
    }
}

/// The command prefix that runs a locally installed package binary.
pub fn runner(manager: BuildTool) -> &'static [&'static str] {
    match manager {
        BuildTool::Pnpm => &["pnpm", "exec"],
        BuildTool::Yarn => &["yarn"],
        BuildTool::Bun => &["bunx"],
        _ => &["npx"],
    }
}

/// The tools of a Node project, read through `setup`, with its own test runner.
pub fn tools<'a>(setup: &dyn ToolchainSetup, project: &'a Project, preset: Option<Preset>) -> NodeTools<'a> {
    let manifest = setup.package_manifest(&project.root);
    let test_gate = test_gate(project, &manifest);
    NodeTools {
        project,
        preset,
        available: setup.runner_available(project),
        test_gate,
        own_test_config: setup.user_config(&project.root, test_gate).is_some(),
        check_syncs_svelte_kit: manifest.check.as_deref().is_some_and(|check| check.contains("svelte-kit sync")),
    }
}

/// What the gate commands depend on.
pub struct NodeTools<'a> {
    pub project: &'a Project,
    pub preset: Option<Preset>,
    pub available: bool,
    pub test_gate: &'static str,
    /// Whether the project keeps its own test runner config, which init leaves unchanged.
    pub own_test_config: bool,
    /// Whether the `check` script runs `svelte-kit sync` before `svelte-check`.
    pub check_syncs_svelte_kit: bool,
}

impl NodeTools<'_> {
    fn command(&self, arguments: &[&str]) -> Vec<String> {
        runner(self.project.build_tool).iter().chain(arguments).map(|argument| (*argument).to_owned()).collect()
    }

    fn option(&self, id: &str, command: Vec<String>) -> GateOption {
        let name = self.project.build_tool.display_name();
        let availability = if self.available { format!("{name} command available; init adds the tool as a dev dependency.") } else { format!("{name} is unavailable; install {name} before running this gate.") };
        GateOption { id: id.to_owned(), command, available: self.available, availability, settings: Vec::new() }
    }

    fn mutation_unavailable(&self) -> bool {
        self.project.language == Language::TypeScript && self.project.framework == Framework::Angular
    }

    /// The framework's own checker, or `tsc` when it has none.
    fn type_check(&self) -> GateOption {
        let script = |name: &str| {
            let manager = match self.project.build_tool {
                BuildTool::Pnpm => "pnpm",
                BuildTool::Yarn => "yarn",
                BuildTool::Bun => "bun",
                _ => "npm",
            };
            vec![manager.to_owned(), "run".to_owned(), name.to_owned()]
        };
        let command = match self.project.framework {
            Framework::Vue => self.command(&["vue-tsc", "--build"]),
            Framework::Svelte if self.check_syncs_svelte_kit => script("check"),
            Framework::Svelte => self.command(&["svelte-check"]),
            Framework::Astro => self.command(&["astro", "check"]),
            Framework::Angular => self.command(&["ngc", "-p", "tsconfig.app.json", "--noEmit"]),
            _ => self.command(&["tsc", "--noEmit", "--pretty", "false"]),
        };
        self.option(type_check_id(self.project.framework), command)
    }

    /// The test runner's gate; it writes `coverage/lcov.info`, and a project's own config gets the
    /// reporter flags Ward's Vitest config would otherwise set.
    fn tests(&self) -> GateOption {
        let own = self.own_test_config;
        match self.test_gate {
            JEST if own => self.option(JEST, self.command(&[JEST, "--coverage", "--coverageReporters=text", "--coverageReporters=lcov"])),
            JEST => self.option(JEST, self.command(&[JEST, "--coverage"])),
            BUN_TEST => self.option(BUN_TEST, ["bun", "test", "--coverage", "--coverage-reporter=text", "--coverage-reporter=lcov"].map(str::to_owned).to_vec()),
            NG_TEST => self.option(NG_TEST, self.command(&["ng", "test", "--watch=false", "--coverage"])),
            _ if own => self.option(VITEST, self.command(&[VITEST, "run", "--coverage", "--coverage.reporter=text", "--coverage.reporter=lcov"])),
            _ => self.option(VITEST, self.command(&[VITEST, "run", "--coverage"])),
        }
    }

    /// The coverage check reads the test gate's lcov report; Bun measures no branches.
    fn coverage(&self) -> Option<GateOption> {
        if self.test_gate == NG_TEST {
            return None;
        }
        let lines = if Preset::strict_gates(self.preset) { STRICT_LINES } else { STANDARD_LINES };
        let mut settings = vec![("minimum".to_owned(), lines.to_string())];
        if Preset::strict_gates(self.preset) && self.test_gate != BUN_TEST {
            settings.push(("minimum-branches".to_owned(), STRICT_BRANCHES.to_string()));
        }
        Some(GateOption { settings, ..GateOption::native(COVERAGE, "Reads the lcov report that the test gate writes; it runs no command.") })
    }

    /// The type check for TypeScript, the tests, the coverage check and Stryker.
    pub fn gates(&self) -> Vec<GateOption> {
        let mut gates = Vec::new();
        if self.project.language == Language::TypeScript {
            gates.push(self.type_check());
        }
        gates.push(self.tests());
        gates.extend(self.coverage());
        if !self.mutation_unavailable() {
            gates.push(self.option(STRYKER, self.command(&[STRYKER, "run"])));
        }
        gates
    }
}

fn type_check_id(framework: Framework) -> &'static str {
    match framework {
        Framework::Vue => "vue-tsc",
        Framework::Svelte => "svelte-check",
        Framework::Astro => "astro-check",
        Framework::Angular => "ngc",
        _ => "tsc",
    }
}

/// The gates a preset selects; Angular has no Stryker runner, and `ng test` no coverage check.
pub fn preset_gates(project: &Project, test_gate: &'static str, preset: Preset) -> Vec<&'static str> {
    let typescript = project.language == Language::TypeScript;
    let mut gates = Vec::new();
    if typescript {
        gates.push(type_check_id(project.framework));
    }
    gates.push(test_gate);
    if test_gate != NG_TEST {
        gates.push(COVERAGE);
    }
    if Preset::strict_gates(Some(preset)) && !(typescript && project.framework == Framework::Angular) {
        gates.push(STRYKER);
    }
    gates
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(build_tool: BuildTool, framework: Framework) -> Project {
        Project::new(PathBuf::from("/p"), Language::TypeScript, build_tool, framework)
    }

    #[test]
    fn the_runner_and_framework_decide_the_commands() {
        let bun = project(BuildTool::Bun, Framework::None);
        let manifest = PackageManifest::default();
        assert_eq!(test_gate(&bun, &manifest), BUN_TEST);
        let gates = NodeTools { project: &bun, preset: Some(Preset::Strict), available: false, test_gate: BUN_TEST, own_test_config: false, check_syncs_svelte_kit: false }.gates();
        assert_eq!(gates[0].command.join(" "), "bunx tsc --noEmit --pretty false");
        assert_eq!(gates[2].settings, [("minimum".to_owned(), "85".to_owned())]);
        let svelte = project(BuildTool::Pnpm, Framework::Svelte);
        let gates = NodeTools { project: &svelte, preset: None, available: true, test_gate: VITEST, own_test_config: true, check_syncs_svelte_kit: true }.gates();
        assert_eq!(gates[0].command.join(" "), "pnpm run check");
        assert_eq!(gates[1].command.join(" "), "pnpm exec vitest run --coverage --coverage.reporter=text --coverage.reporter=lcov");
        let angular = project(BuildTool::Npm, Framework::Angular);
        assert_eq!(test_gate(&angular, &manifest), NG_TEST);
        assert_eq!(preset_gates(&angular, NG_TEST, Preset::Strict), ["ngc", "ng-test"]);
    }
}
