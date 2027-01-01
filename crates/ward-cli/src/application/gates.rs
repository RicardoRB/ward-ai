//! Creates one gate per configured check: command gates here, in-process gates through a port.

use crate::application::command_gate::CommandQualityGate;
use crate::domain::partial::Focus;
use crate::domain::config::{GateConfiguration, WardConfiguration, WardError};
use crate::application::member_checks;
use crate::domain::finding::GateFindings;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use std::rc::Rc;

/// A check of a gate's configuration against the project, made before any gate runs; an error
/// stops the whole run, as a configuration error does.
pub trait GatePreflight {
    /// # Errors
    /// Fails when the enabled `check` cannot run in `project`.
    fn verify(&self, check: &GateConfiguration, project: &Project) -> Result<(), WardError>;
}

/// The gates that run inside Ward (`ward`, `ward-format`, `secrets` and the other native types).
/// The rule engine, the Python checks and the formatter plug in behind this port.
pub trait NativeGates {
    /// The gate of `check`, narrowed as `focus` says.
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate>;
}

/// Types that Ward runs itself, whatever the command says.
const NATIVE_TYPES: [&str; 13] = [
    "xcodebuild-test",
    "ward",
    "ward-format",
    "license",
    "secrets",
    "crap",
    "coverage",
    "vulnerabilities",
    "dependency-trust",
    "build-policy",
    "openapi-lint",
    "openapi-diff",
    "openapi-compat",
];
/// Types whose `minimum` is checked against the report of the tool.
const SCORED_TYPES: [&str; 5] = ["stryker", "mutation", "mutmut", "cargo-mutants", "stryker-net"];
const REPORT_ONLY_TYPES: [&str; 2] = ["swift-coverage", "android-coverage"];

/// Whether Ward runs the check itself instead of its command.
pub fn is_native(check: &GateConfiguration) -> bool {
    let kind = check.gate_type.as_str();
    NATIVE_TYPES.contains(&kind)
        || REPORT_ONLY_TYPES.contains(&kind)
        || (kind == "api-compat" && check.command.is_empty())
        || (SCORED_TYPES.contains(&kind) && check.minimum.is_some())
}

/// A gate that does not run and reports SKIPPED with a reason.
pub struct SkippedQualityGate {
    name: String,
    summary: String,
}

impl SkippedQualityGate {
    pub fn new(name: &str, summary: &str) -> SkippedQualityGate {
        SkippedQualityGate { name: name.to_owned(), summary: summary.to_owned() }
    }
}

impl QualityGate for SkippedQualityGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, _: &Project) -> GateResult {
        GateResult { summary: Some(self.summary.clone()), ..GateResult::new(&self.name, GateStatus::Skipped) }
    }
}

/// Labels the result of a check with the tool type that decides its behaviour.
pub struct TypedQualityGate {
    gate_type: String,
    inner: Box<dyn QualityGate>,
}

impl TypedQualityGate {
    pub fn new(gate_type: &str, inner: Box<dyn QualityGate>) -> TypedQualityGate {
        TypedQualityGate { gate_type: gate_type.to_owned(), inner }
    }
}

impl QualityGate for TypedQualityGate {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn execute(&self, project: &Project) -> GateResult {
        self.inner.execute(project).with_type(&self.gate_type)
    }
}

/// Runs a gate in a package below the project root, so its command and its reports are found there.
struct InDirectory {
    directory: String,
    inner: Box<dyn QualityGate>,
}

impl QualityGate for InDirectory {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn execute(&self, project: &Project) -> GateResult {
        log::debug!("event=gate-directory gate={} directory={}", self.inner.name(), self.directory);
        let result = self.inner.execute(&project.within(Some(&self.directory)));
        // Findings name files from the repository root, as users and agents open them.
        let items = result.findings.items().iter().map(|finding| member_checks::rebased(finding, &self.directory)).collect();
        GateResult { findings: GateFindings::of(items).with_limit(result.findings.limit()), ..result }
    }
}

pub struct GateFactory {
    executor: Rc<dyn CommandExecutor>,
    native: Box<dyn NativeGates>,
}

impl GateFactory {
    pub fn new(executor: Rc<dyn CommandExecutor>, native: Box<dyn NativeGates>) -> GateFactory {
        GateFactory { executor, native }
    }

    /// One gate per configured check, in declaration order; a disabled check becomes a skipped
    /// gate. `focus` says how an in-process gate narrows, by check name.
    pub fn create(&self, configuration: &WardConfiguration, focus: &[(String, Focus)]) -> Vec<Box<dyn QualityGate>> {
        configuration.checks.iter().map(|check| self.typed(check, focus)).collect()
    }

    fn typed(&self, check: &GateConfiguration, focus: &[(String, Focus)]) -> Box<dyn QualityGate> {
        let inner: Box<dyn QualityGate> = if check.enabled {
            let narrowed = focus.iter().find(|(name, _)| *name == check.name).map(|(_, narrowed)| narrowed);
            let gate = self.gate(check, narrowed.unwrap_or(&Focus::Project));
            match &check.directory {
                Some(directory) => Box::new(InDirectory { directory: directory.clone(), inner: gate }),
                None => gate,
            }
        } else {
            Box::new(SkippedQualityGate::new(&check.name, "Disabled by configuration"))
        };
        Box::new(TypedQualityGate::new(&check.gate_type, inner))
    }

    fn gate(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        if is_native(check) {
            return self.native.create(check, focus);
        }
        Box::new(CommandQualityGate::new(&check.name, Rc::clone(&self.executor), check.command.clone()).defaulting_to(&check.gate_type))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    struct Recording(RefCell<Vec<Vec<String>>>);

    struct Located(RefCell<Vec<(Vec<String>, PathBuf)>>);

    impl CommandExecutor for Located {
        fn execute(&self, command: &[String], directory: &Path) -> CommandResult {
            self.0.borrow_mut().push((command.to_vec(), directory.to_path_buf()));
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    impl CommandExecutor for Recording {
        fn execute(&self, command: &[String], _: &Path) -> CommandResult {
            self.0.borrow_mut().push(command.to_vec());
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    struct Native;

    impl NativeGates for Native {
        fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
            let summary = format!("native {} {}", check.name, focus.paths().join(","));
            Box::new(SkippedQualityGate::new(&check.name, &summary))
        }
    }

    fn project() -> Project {
        Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None)
    }

    fn check(name: &str, gate_type: &str, enabled: bool) -> GateConfiguration {
        GateConfiguration { gate_type: gate_type.to_owned(), ..GateConfiguration::simple(name, enabled, &["tool"]) }
    }

    #[test]
    fn native_types_are_recognised_and_scored_ones_only_with_a_minimum() {
        assert!(is_native(&check("a", "ward", true)));
        assert!(is_native(&check("a", "swift-coverage", true)));
        assert!(!is_native(&check("a", "pytest", true)));
        assert!(!is_native(&check("a", "api-compat", true)));
        assert!(is_native(&GateConfiguration { command: vec![], ..check("a", "api-compat", true) }));
        assert!(!is_native(&check("a", "mutmut", true)));
        assert!(is_native(&GateConfiguration { minimum: Some(60), ..check("a", "mutmut", true) }));
    }

    #[test]
    fn a_check_with_a_type_and_no_command_runs_its_default_in_its_directory() {
        let located = Rc::new(Located(RefCell::new(Vec::new())));
        let factory = GateFactory::new(located.clone(), Box::new(Native));
        let bare = |name: &str, gate_type: &str, directory: Option<&str>| GateConfiguration {
            gate_type: gate_type.to_owned(),
            command: Vec::new(),
            directory: directory.map(str::to_owned),
            ..GateConfiguration::simple(name, true, &[])
        };
        let explicit = GateConfiguration { command: vec!["tsc".to_owned(), "-b".to_owned()], ..bare("explicit", "tsc", Some("apps/web")) };
        let configuration = WardConfiguration {
            checks: vec![bare("types", "tsc", None), bare("unit", "vitest", Some("apps/web")), bare("mutation", "stryker", Some("packages/ui")), explicit],
            max_findings: 50,
            cache: Default::default(),
        };
        let node = Project::new(PathBuf::from("/p"), Language::TypeScript, BuildTool::Pnpm, Framework::None);
        for gate in factory.create(&configuration, &[]) {
            assert_eq!(gate.execute(&node).status, GateStatus::Passed);
        }
        let runs: Vec<(String, PathBuf)> = located.0.borrow().iter().map(|(command, directory)| (command.join(" "), directory.clone())).collect();
        let expected = [
            ("pnpm exec tsc --noEmit --pretty false", PathBuf::from("/p")),
            ("pnpm exec vitest run --coverage --coverage.reporter=text --coverage.reporter=lcov", PathBuf::from("/p").join("apps").join("web")),
            ("pnpm exec stryker run", PathBuf::from("/p").join("packages").join("ui")),
            ("tsc -b", PathBuf::from("/p").join("apps").join("web")),
        ];
        assert_eq!(runs, expected.map(|(command, directory)| (command.to_owned(), directory)));
    }

    struct Reporting;

    impl NativeGates for Reporting {
        fn create(&self, check: &GateConfiguration, _: &Focus) -> Box<dyn QualityGate> {
            struct Gate(String);
            impl QualityGate for Gate {
                fn name(&self) -> &str {
                    &self.0
                }
                fn execute(&self, _: &Project) -> GateResult {
                    let finding = |file: Option<&str>| crate::domain::finding::Finding {
                        tool: "t".to_owned(),
                        rule_id: "r".to_owned(),
                        severity: crate::domain::finding::FindingSeverity::Error,
                        message: "m".to_owned(),
                        file: file.map(str::to_owned),
                        line: Some(3),
                        column: Some(1),
                        help_uri: None,
                        path: Vec::new(),
                        flow_confidence: None,
                        assumptions: Vec::new(),
                        certainty: crate::domain::finding::Certainty::High, test_code: false,
                    };
                    GateResult { findings: GateFindings::of(vec![finding(Some("src/a.ts")), finding(None)]), ..GateResult::new(&self.0, GateStatus::Failed) }
                }
            }
            Box::new(Gate(check.name.clone()))
        }
    }

    #[test]
    fn findings_of_a_check_with_a_directory_name_files_from_the_repository_root() {
        let factory = GateFactory::new(Rc::new(Recording(RefCell::new(Vec::new()))), Box::new(Reporting));
        let at = |directory: Option<&str>| GateConfiguration { directory: directory.map(str::to_owned), ..check("ward", "ward", true) };
        let configuration = WardConfiguration { checks: vec![at(Some("apps/web")), at(None)], max_findings: 50, cache: Default::default() };
        let results: Vec<GateResult> = factory.create(&configuration, &[]).iter().map(|gate| gate.execute(&project())).collect();
        let files = |result: &GateResult| result.findings.items().iter().map(|finding| finding.file.clone()).collect::<Vec<_>>();
        assert_eq!(files(&results[0]), [Some("apps/web/src/a.ts".to_owned()), None]);
        assert_eq!(files(&results[1]), [Some("src/a.ts".to_owned()), None]);
    }

    #[test]
    fn each_check_becomes_a_typed_gate_in_declaration_order() {
        let recording = Rc::new(Recording(RefCell::new(Vec::new())));
        let factory = GateFactory::new(recording.clone(), Box::new(Native));
        let configuration = WardConfiguration {
            checks: vec![check("run", "pytest", true), check("off", "pytest", false), check("fmt", "ward-format", true)],
            max_findings: 50,
            cache: Default::default(),
        };
        let focus = vec![("fmt".to_owned(), Focus::Analyse(vec!["a.py".to_owned()]))];
        let results: Vec<GateResult> = factory.create(&configuration, &focus).iter().map(|g| g.execute(&project())).collect();
        assert_eq!(results.iter().map(|r| r.status).collect::<Vec<_>>(), [GateStatus::Passed, GateStatus::Skipped, GateStatus::Skipped]);
        assert_eq!(results.iter().map(|r| r.gate_type.as_str()).collect::<Vec<_>>(), ["pytest", "pytest", "ward-format"]);
        assert_eq!(results[1].summary.as_deref(), Some("Disabled by configuration"));
        assert_eq!(results[2].summary.as_deref(), Some("native fmt a.py"));
        assert_eq!(recording.0.borrow().as_slice(), [vec!["tool".to_owned()]]);
        assert_eq!(factory.create(&configuration, &focus)[0].name(), "run");
    }
}

/// Every type Ward runs itself, and so reports findings for, is a defined gate type
/// (`FindingSourceContractTest`).
#[cfg(test)]
mod contract_tests {
    use super::*;
    use crate::domain::gate_definitions;

    #[test]
    fn every_native_scored_and_report_only_type_is_a_defined_gate() {
        for gate_type in NATIVE_TYPES.iter().chain(&SCORED_TYPES).chain(&REPORT_ONLY_TYPES) {
            assert!(gate_definitions::is_supported(gate_type), "native gate for undefined type {gate_type}");
        }
    }
}
