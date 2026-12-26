//! Init for an npm, pnpm, Yarn or Bun package: it adds the dev dependencies the gates need to
//! `package.json` and installs them, writes Ward's Vitest and Stryker configs unless the project
//! keeps its own, and restores `package.json` and the lock file when the install fails.

mod catalog;
mod json_edit;

use crate::infrastructure::best_effort::best_effort;
use super::on_path;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::init::{Approval, BuildFileChange, ConfigTarget, GateOption, MemberScripts, PackageManifest, Preset, Restore, ToolchainSetup, WorkspaceMember};
use crate::domain::process::{CommandExecutor, CommandResult};
use crate::domain::project::{BuildTool, Framework, Language, Project, TaskRunner};
use crate::infrastructure::project::{has_node_sources, node_members, node_project_at};
use catalog::Package;
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const PACKAGE_JSON: &str = "package.json";
const MARKERS: [&str; 2] = ["// managed-by: ward", "# managed-by: ward"];
const MINIMUM_NODE: u32 = 22;
/// How many lines of a failed install the error shows.
const FAILURE_LINES: usize = 8;
const VITEST_CONFIG: &str = "import { defineConfig } from \"vitest/config\";\n\nexport default defineConfig({\n  test: {\n    coverage: {\n      provider: \"v8\",\n      reporter: [\"text\", \"lcov\"],\n    },\n  },\n});\n";
// Stryker has no Bun runner plugin; its command runner runs the whole suite per mutant.
/// The Stryker keys that sort before `mutate` when it runs `bun test` (the keys stay in ascending order).
const BUN_RUNNER_OPTIONS: &str = "  commandRunner: {\n    command: \"bun test\",\n  },\n  coverageAnalysis: \"off\",\n";
const ANGULAR_NO_COVERAGE: &str = "Coverage minimums are not enforced for this Angular project: angular.json sets no coverageThresholds, so ng-test checks no coverage. Set coverageThresholds under the test target's options in angular.json (or in karma.conf.js for Karma), or add a [checks.coverage] check with uses = \"coverage\", a minimum and the report path of the lcov file ng test writes, to enforce a minimum from ward.toml.";
const ANGULAR_NO_MUTATION: &str = "Mutation testing is not offered for Angular: no Stryker runner works with Angular's test builder, so the strict preset omits stryker.";
const STRICT_MUTATION: u32 = 60;
const TURBO_JSON: &str = "turbo.json";

pub struct NodeSetup {
    executor: Rc<dyn CommandExecutor>,
}

impl NodeSetup {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> NodeSetup {
        NodeSetup { executor }
    }

    /// The packages to add, the compatibility of the project with them, and the warnings to show.
    fn assess(&self, project: &Project, gates: &[GateOption]) -> (Vec<Package>, catalog::Compatibility, Vec<String>) {
        let manifest = self.package_manifest(&project.root);
        let missing = catalog::missing(gates, &manifest, (project.task_runner == TaskRunner::Turbo).then_some("turbo"));
        let ids: Vec<&str> = gates.iter().map(|gate| gate.id.as_str()).collect();
        let compatibility = catalog::check(node_major(project), &manifest, &missing, &ids);
        (missing, compatibility, node_warning(project).into_iter().collect())
    }

    fn install(&self, project: &Project, restore: &[(PathBuf, Option<String>)]) -> Result<(), String> {
        let command = vec![project.build_executable().to_owned(), "install".to_owned()];
        log::info!("event=node-install-start manager={}", project.build_executable());
        let result = self.executor.execute(&command, &project.root);
        log::info!("event=node-install-complete exit={}", result.exit_code);
        if result.exit_code == 0 {
            return Ok(());
        }
        log::info!("event=node-rollback");
        for (file, original) in restore {
            match original {
                Some(text) => fs::write(file, text).map_err(|error| format!("Could not write {}: {error}", file.display()))?,
                None if file.exists() => fs::remove_file(file).map_err(|error| format!("Could not remove {}: {error}", file.display()))?,
                None => {}
            }
        }
        Err(format!("`{}` failed with exit code {}; package.json and {} were restored.{}", command.join(" "), result.exit_code, file_name(&lock_file(project)), last_lines(&result)))
    }
}

/// The end of what a failed command printed: the user cannot see it by running it again, since the
/// files it failed on are restored.
fn last_lines(result: &CommandResult) -> String {
    let printed = if result.stderr.trim().is_empty() { &result.stdout } else { &result.stderr };
    let lines: Vec<&str> = printed.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(FAILURE_LINES)..].iter().map(|line| format!("\n  {line}")).collect()
}

fn file_name(file: &Path) -> String {
    file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The Node major detection found; detection always yields digits, 24 by default.
fn node_major(project: &Project) -> u32 {
    project.language_version.parse().unwrap_or(u32::MAX)
}

fn node_warning(project: &Project) -> Option<String> {
    let major = node_major(project);
    (project.build_tool != BuildTool::Bun && major < MINIMUM_NODE).then(|| format!("Ward supports Node 22 and 24; the project uses Node {major}, and Ward may not work with it."))
}

/// The lock file the install rewrites; Bun keeps a binary `bun.lockb` it already has.
fn lock_file(project: &Project) -> PathBuf {
    let root = &project.root;
    root.join(match project.build_tool {
        BuildTool::Pnpm => "pnpm-lock.yaml",
        BuildTool::Yarn => "yarn.lock",
        BuildTool::Bun if root.join("bun.lockb").is_file() => "bun.lockb",
        BuildTool::Bun => "bun.lock",
        _ => "package-lock.json",
    })
}

fn cannot_edit(file: &Path, reason: &str) -> String {
    format!("Ward cannot edit {}: {reason}. Fix the file, then run init again.", file.display())
}

fn read(file: &Path) -> Option<String> {
    fs::read_to_string(file).ok()
}

fn owned(text: &str) -> bool {
    MARKERS.iter().any(|marker| text.starts_with(marker))
}

fn manifest_json(root: &Path) -> serde_json::Map<String, Value> {
    read(&root.join(PACKAGE_JSON)).and_then(|text| serde_json::from_str::<Value>(&text).ok()).and_then(|value| value.as_object().cloned()).unwrap_or_default()
}

/// A project's own bunfig.toml keeps its threshold, which Ward does not read.
fn bunfig_warning(project: &Project, gates: &[GateOption]) -> Vec<String> {
    let bunfig = project.root.join("bunfig.toml");
    let kept = gates.iter().any(|gate| gate.id == "bun-test") && read(&bunfig).is_some_and(|text| !owned(&text));
    if kept { vec!["bunfig.toml is kept as you wrote it; a [test] coverageThreshold it sets still applies to bun-test, and Ward reads only the minimum of the coverage check in ward.toml.".to_owned()] } else { Vec::new() }
}

/// The first file at `root` whose name has one of `prefixes` and is not Ward's, by name.
fn first_config(root: &Path, prefixes: &[&str]) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(root).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.file_name().and_then(|name| name.to_str()).is_some_and(|name| prefixes.iter().any(|prefix| name.starts_with(prefix)))).collect();
    files.sort();
    files.into_iter().find(|file| file.is_file() && read(file).is_some_and(|text| !owned(&text)))
}

/// The user's own config, kept as it is, with a note when it may hold a coverage threshold; a
/// config inside package.json is already part of the plan.
fn keep_own(targets: &mut Vec<ConfigTarget>, root: &Path, config: PathBuf, coverage_tool: bool) {
    if config != root.join(PACKAGE_JSON) {
        let detail = coverage_tool.then(|| format!("kept: your {}; a coverage threshold it sets still applies to the tool, and Ward reads only the minimum of the coverage check in ward.toml", file_name(&config)));
        targets.push(ConfigTarget::Keep { file: config, detail });
    }
}

/// A coverage config Ward wrote with a threshold in an earlier version holds nothing else.
fn retired(targets: &mut Vec<ConfigTarget>, file: PathBuf) {
    if read(&file).is_some_and(|text| owned(&text)) {
        let detail = format!("removed: Ward's earlier {}; the minimum is in ward.toml", file_name(&file));
        targets.push(ConfigTarget::Remove { file, detail });
    }
}

/// Ward's Stryker config; it fails below a minimum score only for a preset that sets one. A Vue,
/// Svelte or Astro project mutates script files only, since instrumenting components breaks them.
fn stryker_config(test_gate: &str, preset: Option<Preset>, framework: Framework) -> String {
    let bun = test_gate == "bun-test";
    let runner_options = if bun { BUN_RUNNER_OPTIONS } else { "" };
    let runner = if bun { "command" } else { test_gate };
    let mutate = if matches!(framework, Framework::Vue | Framework::Svelte | Framework::Astro) { "  mutate: [\"src/**/*.{js,ts,jsx,tsx,mjs,mts,cts,cjs}\"],\n" } else { "" };
    let threshold = if Preset::strict_gates(preset) { format!("    break: {STRICT_MUTATION},\n") } else { String::new() };
    format!("export default {{\n{runner_options}{mutate}  reporters: [\"json\", \"clear-text\", \"progress\"],\n  testRunner: \"{runner}\",\n  thresholds: {{\n{threshold}    high: 80,\n    low: 60,\n  }},\n}};\n")
}

/// The turbo.json definition of a task Ward adds; tests wait for the dependencies' builds.
fn task_definition(task: &str, build: bool) -> String {
    match task {
        "test" if build => "{ \"dependsOn\": [\"^build\"], \"outputs\": [\"coverage/**\"] }".to_owned(),
        "test" => "{ \"outputs\": [\"coverage/**\"] }".to_owned(),
        "mutation" => "{ \"outputs\": [\"reports/**\"] }".to_owned(),
        _ => "{}".to_owned(),
    }
}

fn js_marker(preset: Option<Preset>) -> String {
    preset.map_or_else(|| "// managed-by: ward\n".to_owned(), |preset| format!("// managed-by: ward preset={}\n", preset.id()))
}

impl ToolchainSetup for NodeSetup {
    fn handles(&self, project: &Project) -> bool {
        project.language == Language::TypeScript || has_node_sources(&project.root)
    }

    fn runner_available(&self, project: &Project) -> bool {
        on_path(project.build_executable())
    }

    fn package_manifest(&self, root: &Path) -> PackageManifest {
        let manifest = manifest_json(root);
        let mut dependencies = std::collections::BTreeMap::new();
        for section in ["dependencies", "devDependencies"] {
            let entries = manifest.get(section).and_then(Value::as_object).into_iter().flatten();
            dependencies.extend(entries.filter_map(|(name, version)| Some((name.clone(), version.as_str()?.to_owned()))));
        }
        let script = |name: &str| manifest.get("scripts").and_then(|scripts| scripts.get(name)).and_then(Value::as_str).map(str::to_owned);
        let package_manager = manifest.get("packageManager").and_then(Value::as_str).map(str::to_owned);
        PackageManifest { dependencies, check: script("check"), prepare: script("prepare"), package_manager }
    }

    /// Vitest prefers vitest.config over vite.config, so a Ward vitest.config would hide the user's.
    fn user_config(&self, root: &Path, tool: &str) -> Option<PathBuf> {
        let prefixes: &[&str] = match tool {
            "vitest" => &["vitest.config.", "vite.config."],
            "jest" => &["jest.config."],
            "stryker" => &["stryker.conf.", "stryker.config.", ".stryker.conf.", ".stryker.config."],
            _ => return None,
        };
        let found = first_config(root, prefixes);
        if found.is_none() && tool == "jest" && manifest_json(root).contains_key("jest") {
            return Some(root.join(PACKAGE_JSON));
        }
        if let Some(file) = &found {
            log::debug!("event=node-user-config gate={tool} file={}", file_name(file));
        }
        found
    }

    fn plan_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        let file = project.root.join(PACKAGE_JSON);
        let (missing, compatibility, mut details) = self.assess(project, gates);
        if !compatibility.findings.is_empty() {
            details.extend(compatibility.findings.iter().map(|(tool, message)| format!("INCOMPATIBLE {tool}: {message}")));
            return Ok(vec![PlannedFileChange { file, action: FileAction::Conflict, details }]);
        }
        if missing.is_empty() {
            details.extend(bunfig_warning(project, gates));
            return Ok(vec![PlannedFileChange { file, action: FileAction::Unchanged, details }]);
        }
        details.extend(missing.iter().map(|tool| format!("add devDependency {} {}", tool.name, tool.version)));
        details.extend(compatibility.notes);
        details.extend(bunfig_warning(project, gates));
        if project.task_runner != TaskRunner::TurboMember {
            details.push(format!("run {} install, which updates {}", project.build_executable(), file_name(&lock_file(project))));
        }
        Ok(vec![PlannedFileChange { file, action: FileAction::Modify, details }])
    }

    fn apply_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<BuildFileChange, String> {
        let (missing, compatibility, mut warnings) = self.assess(project, gates);
        warnings.extend(bunfig_warning(project, gates));
        if !compatibility.findings.is_empty() {
            return Err(compatibility.findings.iter().map(|(_, message)| message.as_str()).collect::<Vec<_>>().join(" "));
        }
        warnings.extend(compatibility.notes);
        if missing.is_empty() {
            return Ok(BuildFileChange { warnings, ..BuildFileChange::default() });
        }
        let file = project.root.join(PACKAGE_JSON);
        let original = read(&file).ok_or_else(|| format!("Could not read {}", file.display()))?;
        let entries: Vec<(String, String)> = missing.iter().map(|tool| (tool.name.clone(), json_edit::quoted(&tool.version))).collect();
        let edited = json_edit::add_members(&original, "devDependencies", &entries).map_err(|error| cannot_edit(&file, &error))?;
        let mut restore = vec![(file.clone(), Some(original))];
        let member = project.task_runner == TaskRunner::TurboMember;
        if !member {
            let lock = lock_file(project);
            restore.push((lock.clone(), read(&lock)));
        }
        fs::write(&file, edited).map_err(|error| format!("Could not write {}: {error}", file.display()))?;
        log::info!("event=node-dependencies-added count={} manager={}", missing.len(), project.build_executable());
        // The root's install covers its members.
        if !member {
            self.install(project, &restore)?;
        }
        Ok(BuildFileChange { heading: "Updated package.json with dev dependencies:".to_owned(), tools: missing.into_iter().map(|tool| tool.name).collect(), warnings, restore })
    }

    fn config_targets(&self, project: &Project, preset: Option<Preset>, gates: &[GateOption]) -> Vec<ConfigTarget> {
        let root = &project.root;
        let has = |id: &str| gates.iter().any(|gate| gate.id == id);
        let mut targets = Vec::new();
        if has("vitest") {
            match self.user_config(root, "vitest") {
                Some(config) => keep_own(&mut targets, root, config, true),
                None => targets.push(ConfigTarget::Write { file: root.join("vitest.config.mjs"), content: format!("{}{VITEST_CONFIG}", js_marker(None)) }),
            }
        }
        if let Some(config) = self.user_config(root, "jest").filter(|_| has("jest")) {
            keep_own(&mut targets, root, config, true);
        }
        retired(&mut targets, root.join("jest.config.mjs"));
        retired(&mut targets, root.join("bunfig.toml"));
        if has("stryker") {
            match self.user_config(root, "stryker") {
                Some(config) => keep_own(&mut targets, root, config, false),
                None => {
                    let test_gate = ["jest", "bun-test"].into_iter().find(|id| has(id)).unwrap_or("vitest");
                    targets.push(ConfigTarget::Write { file: root.join("stryker.config.mjs"), content: format!("{}{}", js_marker(preset), stryker_config(test_gate, preset, project.framework)) });
                }
            }
        }
        targets
    }

    fn notes(&self, project: &Project, preset: Option<Preset>) -> Vec<String> {
        if project.language != Language::TypeScript || project.framework != Framework::Angular {
            return Vec::new();
        }
        let mut notes = Vec::new();
        let thresholds = read(&project.root.join("angular.json")).is_some_and(|text| Regex::new(r#""coverageThresholds"\s*:\s*\{[^}]*"lines"\s*:"#).is_ok_and(|pattern| pattern.is_match(&text)));
        if !thresholds {
            notes.push(ANGULAR_NO_COVERAGE.to_owned());
        }
        if Preset::strict_gates(preset) {
            notes.push(ANGULAR_NO_MUTATION.to_owned());
        }
        notes
    }

    fn workspace_members(&self, project: &Project) -> Vec<WorkspaceMember> {
        if project.task_runner != TaskRunner::Turbo {
            return Vec::new();
        }
        node_members(&project.root)
            .into_iter()
            .map(|dir| {
                let manifest = manifest_json(&dir);
                let name = manifest.get("name").and_then(Value::as_str).map_or_else(|| file_name(&dir), str::to_owned);
                let scripts = manifest.get("scripts").and_then(Value::as_object).into_iter().flatten().filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned()))).collect();
                let member = Project { task_runner: TaskRunner::TurboMember, ..node_project_at(&dir) };
                WorkspaceMember { name, project: member, scripts }
            })
            .collect()
    }

    fn defined_tasks(&self, root: &Project) -> Vec<String> {
        read(&root.root.join(TURBO_JSON)).and_then(|text| json_edit::names(&text, "tasks").ok()).unwrap_or_default()
    }

    fn apply_workspace(&self, root: &Project, members: &[MemberScripts], tasks: &[String], replace: bool) -> Result<(Restore, Vec<String>), String> {
        let mut restore = Vec::new();
        let mut kept = Vec::new();
        let outcome = (|| {
            for member in members {
                let file = member.directory.join(PACKAGE_JSON);
                let original = read(&file).ok_or_else(|| format!("Could not read {}", file.display()))?;
                let mut edited = original.clone();
                for (name, command) in &member.scripts {
                    let current = json_edit::string_text(&edited, "scripts", name).map_err(|error| cannot_edit(&file, &error))?;
                    if current.is_some() && !replace {
                        kept.push(format!("{} keeps its {name} script", member.name));
                        continue;
                    }
                    edited = json_edit::with_script(&edited, name, command).map_err(|error| cannot_edit(&file, &error))?;
                }
                if edited != original {
                    restore.push((file.clone(), Some(original)));
                    fs::write(&file, edited).map_err(|error| format!("Could not write {}: {error}", file.display()))?;
                }
            }
            let file = root.root.join(TURBO_JSON);
            let original = read(&file).ok_or_else(|| format!("Ward cannot write turbo.json: {} does not exist.", file.display()))?;
            let defined = json_edit::names(&original, "tasks").map_err(|error| cannot_edit(&file, &error))?;
            let entries: Vec<(String, String)> = tasks.iter().filter(|task| !defined.contains(task)).map(|task| (task.clone(), task_definition(task, defined.iter().any(|name| name == "build")))).collect();
            if !entries.is_empty() {
                let edited = json_edit::add_members(&original, "tasks", &entries).map_err(|error| cannot_edit(&file, &error))?;
                restore.push((file.clone(), Some(original)));
                fs::write(&file, edited).map_err(|error| format!("Could not write {}: {error}", file.display()))?;
            }
            log::info!("event=turbo-workspace-written members={} tasks={}", members.len(), entries.len());
            Ok::<(), String>(())
        })();
        match outcome {
            Ok(()) => Ok((restore, kept)),
            Err(message) => {
                for (file, original) in restore.iter().rev() {
                    best_effort("workspace-restore-failed", fs::write(file, original.as_deref().unwrap_or_default()));
                }
                Err(message)
            }
        }
    }

    fn architecture(&self, project: &Project, _style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let root = if project.root.join("src").is_dir() { "src" } else { "." };
        Ok((vec![root.to_owned()], Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct NoCommands;

    impl CommandExecutor for NoCommands {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::could_not_start("none", "not run", Duration::ZERO)
        }
    }

    const TURBO: &str = "{\"tasks\":{\"build\":{}}}";

    /// A Turborepo root with the members `a` (a `test` script) and `b` (no scripts), and `turbo.json` unless `turbo` is `None`.
    fn turborepo(name: &str, turbo: Option<&str>) -> Project {
        let root = std::env::temp_dir().join(format!("ward-turbo-{name}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        for (member, manifest) in [("a", "{\"name\":\"a\",\"scripts\":{\"test\":\"jest\"}}"), ("b", "{\"name\":\"b\"}")] {
            fs::create_dir_all(root.join("packages").join(member)).unwrap();
            fs::write(root.join("packages").join(member).join(PACKAGE_JSON), manifest).unwrap();
        }
        if let Some(text) = turbo {
            fs::write(root.join(TURBO_JSON), text).unwrap();
        }
        Project::new(root, Language::TypeScript, BuildTool::Npm, Framework::None)
    }

    fn scripts(project: &Project, member: &str, wanted: &[(&str, &str)]) -> MemberScripts {
        let scripts = wanted.iter().map(|(name, command)| ((*name).to_owned(), (*command).to_owned())).collect();
        MemberScripts { name: member.to_owned(), directory: project.root.join("packages").join(member), scripts }
    }

    fn manifest_of(project: &Project, member: &str) -> Value {
        Value::Object(manifest_json(&project.root.join("packages").join(member)))
    }

    fn apply(project: &Project, members: &[MemberScripts], replace: bool) -> Result<(Restore, Vec<String>), String> {
        let tasks = ["build", "test", "lint"].map(str::to_owned);
        NodeSetup::new(Rc::new(NoCommands)).apply_workspace(project, members, &tasks, replace)
    }

    #[test]
    fn a_member_script_that_runs_another_command_is_kept_unless_the_run_replaces_it() {
        let project = turborepo("kept", Some(TURBO));
        let members = [scripts(&project, "a", &[("test", "vitest"), ("lint", "eslint")]), scripts(&project, "b", &[("test", "vitest")])];
        let (restore, kept) = apply(&project, &members, false).unwrap();
        assert_eq!(kept, ["a keeps its test script"]);
        assert_eq!(restore.len(), 3, "both manifests and turbo.json changed");
        assert_eq!(manifest_of(&project, "a")["scripts"], serde_json::json!({ "test": "jest", "lint": "eslint" }));
        assert_eq!(manifest_of(&project, "b")["scripts"], serde_json::json!({ "test": "vitest" }));
        let tasks: Value = serde_json::from_str(&fs::read_to_string(project.root.join(TURBO_JSON)).unwrap()).unwrap();
        assert_eq!(tasks["tasks"].as_object().unwrap().keys().collect::<Vec<_>>(), ["build", "test", "lint"]);
        fs::remove_dir_all(&project.root).unwrap();
    }

    #[test]
    fn replacing_scripts_overwrites_them_and_keeps_nothing() {
        let project = turborepo("replaced", Some(TURBO));
        let (_, kept) = apply(&project, &[scripts(&project, "a", &[("test", "vitest")])], true).unwrap();
        assert!(kept.is_empty());
        assert_eq!(manifest_of(&project, "a")["scripts"]["test"], "vitest");
        fs::remove_dir_all(&project.root).unwrap();
    }

    #[test]
    fn a_failed_workspace_edit_restores_the_files_it_already_wrote() {
        let project = turborepo("failed", None);
        let before = fs::read_to_string(project.root.join("packages/b").join(PACKAGE_JSON)).unwrap();
        let error = apply(&project, &[scripts(&project, "b", &[("test", "vitest")])], false).unwrap_err();
        assert!(error.starts_with("Ward cannot write turbo.json"), "{error}");
        assert_eq!(fs::read_to_string(project.root.join("packages/b").join(PACKAGE_JSON)).unwrap(), before);
        fs::remove_dir_all(&project.root).unwrap();
    }
}
