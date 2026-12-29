//! The `build-policy`, `license`, `vulnerabilities` and `dependency-trust` gates over the dependency inventory of the
//! project's build tool.

use crate::application::analysis::RuleConfigurationFiles;
use crate::application::gates::NativeGates;
use crate::application::run_mode::RunMode;
use crate::domain::partial::Focus;
use crate::domain::config::{GateConfiguration, Resolve};
use crate::domain::gate::{GateResult, QualityGate};
use crate::domain::project::{BuildTool, Project, ProjectDiscovery};
use crate::infrastructure::analysis::core_gates::{failure, into_result};
use std::path::PathBuf;
use std::rc::Rc;
use ward_native_gates::application::build_policy::BuildPolicyGate;
use ward_native_gates::application::build_policy_config;
use ward_native_gates::application::license::LicenseGate;
use ward_native_gates::application::trust::{TrustGate, TrustOptions, TrustScan};
use ward_native_gates::application::vulnerability::{ScanOptions, ScanTarget, VulnerabilityGate, VulnerabilityScan};
use ward_native_gates::domain::gate::{Finding, GateOutcome, Severity};
use ward_native_gates::domain::license::{LicenseSettings, Mode};
use ward_native_gates::infrastructure::dependency::repository_root;
use ward_native_gates::domain::project::{BuildTool as NativeTool, Project as NativeProject};
use ward_native_gates::domain::vulnerability::ignore::{self, IgnoredVuln};
use ward_native_gates::domain::vulnerability::severity::AdvisorySeverity;
use ward_native_gates::infrastructure::bootstrap::license_service;
use ward_native_gates::infrastructure::build_policy::{CargoBuildReader, DotnetBuildReader, FileSystemBuildFiles, GradleBuildReader, MavenBuildReader, NodeBuildReader, PythonBuildReader};
use ward_native_gates::infrastructure::dependency::ToolchainDependencies;
use ward_native_gates::infrastructure::process::ProcessRunner;
use ward_native_gates::infrastructure::trust::{FileManifestTexts, HttpPackageRegistries};
use ward_native_gates::infrastructure::vulnerability::clock::SystemClock;
use ward_native_gates::infrastructure::vulnerability::http::HttpAdvisorySource;
use ward_native_gates::infrastructure::vulnerability::store::FileAdvisoryDatabase;

const TYPES: [&str; 4] = ["build-policy", "license", "vulnerabilities", "dependency-trust"];

/// Where the caches of the build tools are.
#[derive(Debug, Clone)]
pub struct Locations {
    pub home: PathBuf,
    pub gradle_home: Option<String>,
}

pub struct DependencyNativeGates {
    rules: Rc<dyn RuleConfigurationFiles>,
    mode: Rc<RunMode>,
    discovery: Rc<dyn ProjectDiscovery>,
    locations: Locations,
    version: String,
    others: Box<dyn NativeGates>,
}

impl DependencyNativeGates {
    pub fn new(rules: Rc<dyn RuleConfigurationFiles>, mode: Rc<RunMode>, discovery: Rc<dyn ProjectDiscovery>, locations: Locations, version: &str, others: Box<dyn NativeGates>) -> DependencyNativeGates {
        DependencyNativeGates { rules, mode, discovery, locations, version: version.to_owned(), others }
    }
}

impl NativeGates for DependencyNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        if !TYPES.contains(&check.gate_type.as_str()) || !check.command.is_empty() {
            return self.others.create(check, focus);
        }
        Box::new(DependencyGate { check: check.clone(), rules: Rc::clone(&self.rules), discovery: Rc::clone(&self.discovery), offline: self.mode.offline(), locations: self.locations.clone(), version: self.version.clone() })
    }
}

struct DependencyGate {
    check: GateConfiguration,
    rules: Rc<dyn RuleConfigurationFiles>,
    discovery: Rc<dyn ProjectDiscovery>,
    offline: bool,
    locations: Locations,
    version: String,
}

pub(super) fn native_project(project: &Project) -> NativeProject {
    let build_tool = match project.build_tool {
        BuildTool::Maven => NativeTool::Maven,
        BuildTool::Gradle => NativeTool::Gradle,
        BuildTool::Npm => NativeTool::Npm,
        BuildTool::Pnpm => NativeTool::Pnpm,
        BuildTool::Yarn => NativeTool::Yarn,
        BuildTool::Bun => NativeTool::Bun,
        BuildTool::Uv => NativeTool::Uv,
        BuildTool::Poetry => NativeTool::Poetry,
        BuildTool::Cargo => NativeTool::Cargo,
        BuildTool::SwiftPm => NativeTool::SwiftPm,
        BuildTool::Xcode | BuildTool::Tuist | BuildTool::XcodeGen => NativeTool::Xcode,
        BuildTool::Dotnet => NativeTool::Dotnet,
        BuildTool::Pdm | BuildTool::Hatch | BuildTool::Pip | BuildTool::Go | BuildTool::None => NativeTool::Pip,
    };
    let wrapper = project.wrapper && matches!(build_tool, NativeTool::Maven | NativeTool::Gradle);
    NativeProject { repository_root: repository_root(&project.root), ..NativeProject::new(project.root.clone(), build_tool, wrapper) }
}

impl QualityGate for DependencyGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let native = native_project(project);
        match self.check.gate_type.as_str() {
            "build-policy" => self.build_policy(&native),
            "license" => into_result(self.license(&native)),
            "dependency-trust" => into_result(self.trust(project, native)),
            _ => into_result(self.vulnerabilities(project, native)),
        }
    }
}

impl DependencyGate {
    fn inventory(&self) -> ToolchainDependencies {
        ToolchainDependencies::new(Rc::new(ProcessRunner), self.offline)
    }

    /// The inventory of the `vulnerabilities` gate, which a project may keep away from its build tool.
    fn lockfile_inventory(&self) -> ToolchainDependencies {
        match self.check.dependencies.vulnerabilities.resolve {
            Resolve::BuildTool => self.inventory(),
            Resolve::LockfileOnly => self.inventory().lockfile_only(),
        }
    }

    fn build_policy(&self, project: &NativeProject) -> GateResult {
        let name = &self.check.name;
        let settings = match self.rules.read(&project.root, None) {
            None => build_policy_config::defaults(),
            Some(file) => {
                let resolved = build_policy_config::resolve(&file);
                if !resolved.problems.is_empty() {
                    return failure(name, &format!("{} rule configuration error(s)\n{}", resolved.problems.len(), resolved.problems.join("\n")));
                }
                resolved.settings
            }
        };
        if settings.is_empty() {
            return into_result(GateOutcome::of_findings(name, "0 rule(s)", vec![no_rule_selected(name)]));
        }
        let readers: Vec<Box<dyn ward_native_gates::domain::build_policy::BuildModelReader>> =
            vec![Box::new(MavenBuildReader), Box::new(GradleBuildReader), Box::new(NodeBuildReader), Box::new(PythonBuildReader), Box::new(CargoBuildReader), Box::new(DotnetBuildReader)];
        let files = FileSystemBuildFiles::new(readers);
        let inventory = self.inventory();
        into_result(BuildPolicyGate { name: name.clone(), files: &files, inventory: &inventory }.execute(project, &settings))
    }

    fn license(&self, project: &NativeProject) -> GateOutcome {
        let options = &self.check.dependencies.license;
        let settings = LicenseSettings {
            mode: if options.allow { Mode::Allow } else { Mode::Deny },
            patterns: options.patterns.clone(),
            exceptions: options.exceptions.clone(),
            scopes: options.scopes.clone(),
            unknown_fails: options.unknown_fails,
        };
        let service = license_service(Rc::new(ProcessRunner), &self.locations.home, self.locations.gradle_home.as_deref(), self.offline);
        LicenseGate::new(&self.check.name, service, settings).execute(project)
    }

    /// The root and every project nested below it, each with the prefix its files carry.
    fn targets(&self, project: &Project, native: NativeProject) -> Vec<ScanTarget> {
        let nested = self.discovery.nested(&project.root).into_iter().filter(|found| found.root != project.root);
        let nested = nested.map(|found| ScanTarget { prefix: relative(&project.root, &found.root), project: native_project(&found) });
        std::iter::once(ScanTarget { project: native, prefix: String::new() }).chain(nested).collect()
    }

    fn vulnerabilities(&self, project: &Project, native: NativeProject) -> GateOutcome {
        let name = &self.check.name;
        let options = &self.check.dependencies.vulnerabilities;
        let Some(minimum) = AdvisorySeverity::parse(&options.minimum_severity) else {
            return GateOutcome::execution_error(name, "the minimum severity is not valid");
        };
        let source = match HttpAdvisorySource::osv(&self.version) {
            Ok(source) => source,
            Err(message) => return GateOutcome::execution_error(name, &message),
        };
        let inventory = self.lockfile_inventory();
        let scan = VulnerabilityScan { inventory: &inventory, store: &FileAdvisoryDatabase, source: &source, clock: &SystemClock };
        let ignored = if options.honor_suppressions { project_ignores(&project.root) } else { Vec::new() };
        let gate = VulnerabilityGate { name: name.clone(), scan, options: ScanOptions { offline: self.offline, minimum, max_age_days: options.max_age_days }, ignored };
        gate.execute(&self.targets(project, native))
    }

    fn trust(&self, project: &Project, native: NativeProject) -> GateOutcome {
        let settings = &self.check.dependencies.trust;
        let options = TrustOptions { offline: self.offline, minimum_age_days: settings.minimum_age_days, internal: settings.internal.clone() };
        let (inventory, registries) = (self.inventory(), HttpPackageRegistries::public(&self.version));
        let scan = TrustScan { inventory: &inventory, registries: &registries, manifests: &FileManifestTexts, clock: &SystemClock };
        TrustGate { name: self.check.name.clone(), scan, options }.execute(&self.targets(project, native))
    }
}

/// The `[[IgnoredVulns]]` of the `osv-scanner.toml` at the project root; none when there is no file.
fn project_ignores(root: &std::path::Path) -> Vec<IgnoredVuln> {
    let Ok(text) = std::fs::read_to_string(root.join(ignore::FILE)) else { return Vec::new() };
    let ignored = ignore::parse(&text);
    log::debug!("event=osv-ignores file={} ignored={}", ignore::FILE, ignored.len());
    ignored
}

fn relative(root: &std::path::Path, dir: &std::path::Path) -> String {
    dir.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

fn no_rule_selected(gate: &str) -> Finding {
    let names: Vec<String> = ward_native_gates::domain::build_policy::BuildRule::ALL.iter().map(|rule| format!("build.{}", rule.rule_name())).collect();
    Finding {
        gate: gate.to_owned(),
        tool: "build-policy".to_owned(),
        rule: "ward:build/no-rule-selected".to_owned(),
        severity: Severity::Warning,
        message: format!("No build rule is selected, so this gate checked nothing. Select the strict preset or add rules to [select] include in ward-rules.toml: {}", names.join(", ")),
        file: None,
        line: None,
        column: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::GateStatus;
    use crate::domain::project::{Framework, Language};
    use crate::infrastructure::analysis::{FileSystemRuleConfigurations, UnavailableNativeGates};

    fn scratch(name: &str, files: &[(&str, &str)]) -> (Project, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ward-depgate-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        for (file, content) in files {
            assert!(std::fs::write(dir.join(file), content).is_ok());
        }
        (Project::new(dir.clone(), Language::Python, BuildTool::Pip, Framework::None), dir)
    }

    #[test]
    fn the_ignores_of_an_osv_scanner_file_at_the_project_root_are_read() {
        let (_, dir) = scratch("osv-ignores", &[("osv-scanner.toml", "[[IgnoredVulns]]\nid = \"GHSA-1\"\nreason = \"reviewed\"\n")]);
        let ignored = project_ignores(&dir);
        assert_eq!(ignored.iter().map(|ignore| (ignore.id.as_str(), ignore.reason.as_deref())).collect::<Vec<_>>(), [("GHSA-1", Some("reviewed"))]);
        let (_, empty) = scratch("osv-none", &[]);
        assert_eq!(project_ignores(&empty), []);
    }

    fn gates(offline: bool) -> DependencyNativeGates {
        let mode = Rc::new(RunMode::default());
        mode.use_offline(offline);
        DependencyNativeGates::new(Rc::new(FileSystemRuleConfigurations), mode, Rc::new(crate::infrastructure::project::FileSystemProjectDiscovery), Locations { home: PathBuf::from("/nonexistent-ward-home"), gradle_home: None }, "0.0.0", Box::new(UnavailableNativeGates))
    }

    fn check(kind: &str) -> GateConfiguration {
        GateConfiguration { gate_type: kind.to_owned(), ..GateConfiguration::simple(kind, true, &[]) }
    }

    fn run(gates: &DependencyNativeGates, check: &GateConfiguration, project: &Project) -> GateResult {
        gates.create(check, &Focus::Project).execute(project)
    }

    #[test]
    fn the_build_policy_gate_runs_the_strict_rules_without_a_rules_file() {
        let (project, dir) = scratch("bp", &[("requirements.txt", "")]);
        let result = run(&gates(false), &check("build-policy"), &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Passed, Some("4 rule(s), 0 finding(s)")));
    }

    #[test]
    fn the_build_policy_gate_reports_configuration_problems_and_an_empty_selection() {
        let (project, dir) = scratch("bp-config", &[("requirements.txt", ""), ("ward-rules.toml", "version = 1\n[select]\ninclude = [\"build.nope\"]\n")]);
        let broken = run(&gates(false), &check("build-policy"), &project);
        assert_eq!((broken.status, broken.summary.as_deref()), (GateStatus::ExecutionError, Some("1 rule configuration error(s)")));
        assert!(broken.stderr.contains("unknown rule \"build.nope\""));
        assert!(std::fs::write(dir.join("ward-rules.toml"), "version = 1\n").is_ok());
        let none = run(&gates(false), &check("build-policy"), &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((none.status, none.warnings), (GateStatus::Passed, Some(1)));
    }

    #[test]
    fn the_license_gate_fails_on_an_unknown_license_unless_the_check_only_warns() {
        let (project, dir) = scratch("license", &[("requirements.txt", "left-pad==1.0\n")]);
        let strict = run(&gates(true), &check("license"), &project);
        let mut lenient = check("license");
        lenient.dependencies.license.unknown_fails = false;
        let warned = run(&gates(true), &lenient, &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((strict.status, strict.errors), (GateStatus::Failed, Some(1)));
        assert_eq!((warned.status, warned.warnings), (GateStatus::Passed, Some(1)));
    }

    #[test]
    fn the_vulnerabilities_gate_needs_a_stored_database_offline_and_passes_an_empty_project() {
        let (project, dir) = scratch("vuln", &[("requirements.txt", "")]);
        let empty = run(&gates(true), &check("vulnerabilities"), &project);
        assert_eq!(empty.status, GateStatus::Passed);
        assert!(std::fs::write(dir.join("requirements.txt"), "left-pad==1.0\n").is_ok());
        let missing = run(&gates(true), &check("vulnerabilities"), &project);
        let mut severe = check("vulnerabilities");
        severe.dependencies.vulnerabilities.minimum_severity = "huge".to_owned();
        let invalid = run(&gates(true), &severe, &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!(missing.status, GateStatus::ExecutionError);
        assert_eq!(invalid.status, GateStatus::ExecutionError);
    }

    #[test]
    fn the_vulnerabilities_gate_reads_nested_projects_and_lists_those_it_could_not_resolve() {
        let manifest = "[project]\nname = \"sub\"\ndependencies = [\"requests\"]\n[tool.uv]\n";
        let (project, dir) = scratch("nested", &[("requirements.txt", "")]);
        assert!(std::fs::create_dir_all(dir.join("sub")).is_ok());
        assert!(std::fs::write(dir.join("sub/pyproject.toml"), manifest).is_ok());
        let result = run(&gates(true), &check("vulnerabilities"), &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((result.status, result.warnings), (GateStatus::Passed, Some(1)));
        assert!(result.summary.as_deref().is_some_and(|summary| summary.ends_with(", 1 not scanned")));
        assert!(result.stderr.starts_with("warning: sub/uv.lock: the project declares dependencies and has no lockfile"));
    }

    #[test]
    fn a_lockfile_only_vulnerabilities_gate_starts_no_build_tool_and_lists_the_projects_it_could_not_resolve() {
        let (project, dir) = scratch("lockonly", &[("pom.xml", "<project/>")]);
        let maven = Project::new(dir.clone(), Language::Java, BuildTool::Maven, Framework::None);
        let mut lockfile_only = check("vulnerabilities");
        lockfile_only.dependencies.vulnerabilities.resolve = Resolve::LockfileOnly;
        let result = run(&gates(true), &lockfile_only, &maven);
        let _ = (std::fs::remove_dir_all(&dir), project);
        assert_eq!((result.status, result.warnings), (GateStatus::Passed, Some(1)));
        assert!(result.summary.as_deref().is_some_and(|summary| summary.ends_with(", 1 not scanned")));
        assert!(result.stderr.starts_with("warning: pom.xml: Maven has no lockfile, and resolve = \"lockfile-only\" never starts Maven"), "{}", result.stderr);
    }

    #[test]
    fn the_dependency_trust_gate_is_skipped_offline_and_asks_nothing_of_a_project_without_registry_packages() {
        let (project, dir) = scratch("trust", &[("requirements.txt", "left-pad==1.0\n")]);
        let offline = run(&gates(true), &check("dependency-trust"), &project);
        let mut internal = check("dependency-trust");
        internal.dependencies.trust.internal = vec!["left-*".to_owned()];
        let nothing = run(&gates(false), &internal, &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((offline.status, offline.summary.as_deref()), (GateStatus::Skipped, Some("could not verify dependencies, offline: no registry was asked")));
        assert_eq!((nothing.status, nothing.summary.as_deref()), (GateStatus::Passed, Some("0 packages checked")));
    }

    #[test]
    fn other_types_and_checks_with_a_command_go_to_the_gates_behind() {
        let (project, dir) = scratch("other", &[]);
        let mut with_command = check("license");
        with_command.command = vec!["x".to_owned()];
        let behind = run(&gates(true), &with_command, &project);
        let other = run(&gates(true), &check("crap"), &project);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert_eq!((behind.status, other.status), (GateStatus::Unavailable, GateStatus::Unavailable));
    }

    #[test]
    fn every_python_build_tool_maps_to_a_python_inventory() {
        for tool in [BuildTool::Uv, BuildTool::Poetry, BuildTool::Pdm, BuildTool::Hatch, BuildTool::Pip, BuildTool::None] {
            let project = Project::new(PathBuf::from("/p"), Language::Python, tool, Framework::None);
            let expected = match tool {
                BuildTool::Uv => NativeTool::Uv,
                BuildTool::Poetry => NativeTool::Poetry,
                _ => NativeTool::Pip,
            };
            assert_eq!(native_project(&project).build_tool, expected);
        }
    }

    #[test]
    fn every_build_tool_maps_to_a_native_tool_and_only_maven_and_gradle_keep_a_wrapper() {
        let tool = |tool: BuildTool, wrapper: bool| {
            let project = Project { wrapper, ..Project::new(PathBuf::from("/p"), Language::Java, tool, Framework::None) };
            let native = native_project(&project);
            (native.build_tool, native.wrapper)
        };
        let mapped = [
            BuildTool::Maven, BuildTool::Gradle, BuildTool::Npm, BuildTool::Pnpm, BuildTool::Yarn, BuildTool::Bun, BuildTool::Uv, BuildTool::Poetry, BuildTool::Cargo, BuildTool::SwiftPm, BuildTool::Xcode, BuildTool::Tuist, BuildTool::XcodeGen, BuildTool::Dotnet, BuildTool::Pdm,
            BuildTool::Hatch, BuildTool::Pip, BuildTool::Go, BuildTool::None,
        ]
        .map(|build_tool| tool(build_tool, true));
        assert_eq!(mapped.iter().filter(|(_, wrapper)| *wrapper).count(), 2);
        assert_eq!(mapped[0], (NativeTool::Maven, true));
        assert_eq!(mapped[10].0, NativeTool::Xcode);
        assert_eq!(mapped[18].0, NativeTool::Pip);
    }
}
