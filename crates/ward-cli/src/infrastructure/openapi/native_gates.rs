//! The OpenAPI gates among the native gates; every other type goes to the gates behind this one.

use super::{FileSystemProjectFiles, GitRevisionFiles, SystemClock};
use crate::application::analysis::{RuleConfigurationFiles, RuleToolkit};
use crate::application::gates::NativeGates;
use crate::application::openapi::{BaselineKind, Clock, DiffPorts, OpenApiDiffGate, OpenApiLintGate, ProjectFiles, RevisionFiles};
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use std::rc::Rc;

pub struct OpenApiNativeGates {
    toolkit: Rc<RuleToolkit>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    files: Rc<dyn ProjectFiles>,
    diff: DiffPorts,
    others: Box<dyn NativeGates>,
}

impl OpenApiNativeGates {
    pub fn new(
        toolkit: Rc<RuleToolkit>,
        configurations: Rc<dyn RuleConfigurationFiles>,
        executor: Rc<dyn CommandExecutor>,
        others: Box<dyn NativeGates>,
    ) -> OpenApiNativeGates {
        let files: Rc<dyn ProjectFiles> = Rc::new(FileSystemProjectFiles);
        let revisions: Rc<dyn RevisionFiles> = Rc::new(GitRevisionFiles::new(executor));
        let clock: Rc<dyn Clock> = Rc::new(SystemClock);
        let diff = DiffPorts { revisions, files: Rc::clone(&files), clock };
        OpenApiNativeGates { toolkit, configurations, files, diff, others }
    }
}

impl NativeGates for OpenApiNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        let kind = check.gate_type.as_str();
        if !matches!(kind, "openapi-lint" | "openapi-diff" | "openapi-compat") {
            return self.others.create(check, focus);
        }
        let Some(options) = &check.openapi else {
            let message = format!("'checks.{}.spec' is required for an enabled OpenAPI gate", check.name);
            return Box::new(Refused { name: check.name.clone(), message });
        };
        match kind {
            "openapi-lint" => Box::new(OpenApiLintGate::new(
                &check.name,
                &options.spec,
                options.rules_file.as_deref(),
                Rc::clone(&self.toolkit),
                Rc::clone(&self.configurations),
                Rc::clone(&self.files),
            )),
            "openapi-diff" => Box::new(OpenApiDiffGate::new(&check.name, self.diff.clone(), &options.spec, BaselineKind::LastCommit)),
            _ => Box::new(OpenApiDiffGate::new(&check.name, self.diff.clone(), &options.spec, BaselineKind::BaseBranch(options.base.clone()))),
        }
    }
}

/// A gate whose configuration cannot run.
struct Refused {
    name: String,
    message: String,
}

impl QualityGate for Refused {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, _: &Project) -> GateResult {
        GateResult { summary: Some(self.message.clone()), stderr: self.message.clone(), ..GateResult::new(&self.name, GateStatus::ExecutionError) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::config::OpenApiSettings;
    use crate::domain::project::{BuildTool, Framework, Language};
    use crate::infrastructure::analysis::{FileSystemRuleConfigurations, bundled_toolkit};
    use std::path::PathBuf;

    const CLEAN: &str = "openapi: 3.0.3\ninfo:\n  title: Pets\n  description: Pets API.\n  version: 1.0.0\n  contact:\n    name: Team\n    url: https://example.com\n    email: a@example.com\n  license:\n    name: MIT\n    url: https://example.com/license\nservers:\n  - url: https://pets.test/api\n    x-internal: false\ntags:\n  - name: pets\n    description: Pets.\npaths: {}\n";
    const BAD: &str = "openapi: 3.0.3\ninfo:\n  title: Pets\n  version: 1.0.0\npaths:\n  /pets:\n    get:\n      responses:\n        '200':\n          description: ok\n";

    struct Unreachable;

    impl NativeGates for Unreachable {
        fn create(&self, check: &GateConfiguration, _: &Focus) -> Box<dyn QualityGate> {
            Box::new(Refused { name: check.name.clone(), message: "other".to_owned() })
        }
    }

    fn project(name: &str, files: &[(&str, &str)]) -> Project {
        let root: PathBuf = std::env::temp_dir().join(format!("ward-openapi-lint-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        for (path, text) in files {
            std::fs::write(root.join(path), text).expect("file");
        }
        Project::new(root, Language::Python, BuildTool::Pip, Framework::None)
    }

    fn lint(project: &Project, spec: &str, rules_file: Option<&str>) -> GateResult {
        let gates = OpenApiNativeGates::new(
            Rc::new(bundled_toolkit()),
            Rc::new(FileSystemRuleConfigurations),
            Rc::new(crate::infrastructure::process::ProcessCommandExecutor),
            Box::new(Unreachable),
        );
        let mut check = GateConfiguration { gate_type: "openapi-lint".to_owned(), ..GateConfiguration::simple("lint", true, &[]) };
        check.openapi = Some(OpenApiSettings { spec: spec.to_owned(), base: "origin/main".to_owned(), rules_file: rules_file.map(str::to_owned) });
        gates.create(&check, &Focus::Project).execute(project)
    }

    #[test]
    fn a_violation_fails_the_gate_with_its_file_and_position() {
        let project = project("bad", &[("api.yaml", BAD)]);
        let result = lint(&project, "api.yaml", None);
        assert_eq!(result.status, GateStatus::Failed);
        assert!(result.sections.is_empty());
        let visible = result.findings.visible(crate::domain::finding::SeverityThreshold::Info);
        assert!(visible.items.iter().all(|finding| finding.file.as_deref() == Some("api.yaml") && finding.line.is_some()));
        assert!(visible.items.iter().all(|finding| finding.rule_id.starts_with("ward:openapi/")));
    }

    #[test]
    fn a_clean_spec_passes() {
        let project = project("clean", &[("api.yaml", CLEAN)]);
        let result = lint(&project, "api.yaml", None);
        let visible = result.findings.visible(crate::domain::finding::SeverityThreshold::Info);
        let listed: Vec<_> = visible.items.iter().map(|f| (f.rule_id.clone(), f.message.clone())).collect();
        assert_eq!(result.status, GateStatus::Passed, "{listed:?}");
    }

    #[test]
    fn a_missing_spec_fails_and_names_the_file() {
        let project = project("missing", &[]);
        let result = lint(&project, "gone.yaml", None);
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Failed, Some("The OpenAPI spec gone.yaml does not exist.")));
    }

    #[test]
    fn an_inline_ignore_is_refused() {
        let ignored = format!("{CLEAN}x-lint-ignore: [info-contact]\n");
        let project = project("ignore", &[("api.yaml", &ignored)]);
        let result = lint(&project, "api.yaml", None);
        assert_eq!(result.status, GateStatus::Failed);
        assert!(result.summary.unwrap().contains("x-lint-ignore"));
    }

    #[test]
    fn a_rule_the_rules_file_turns_off_does_not_run() {
        let rules = "[rules]\nexclude = [\"ward:openapi/*\"]\n";
        let project = project("excluded", &[("api.yaml", BAD), ("rules.toml", rules)]);
        let result = lint(&project, "api.yaml", Some("rules.toml"));
        assert_ne!(result.status, GateStatus::Failed, "{:?}", result.summary);
    }

    #[test]
    fn a_rules_file_that_does_not_exist_is_an_execution_error() {
        let project = project("norules", &[("api.yaml", CLEAN)]);
        assert_eq!(lint(&project, "api.yaml", Some("nope.toml")).status, GateStatus::ExecutionError);
    }

    #[test]
    fn a_spec_that_does_not_parse_is_an_execution_error() {
        let project = project("broken", &[("api.yaml", "a: 1\n b: 2\n")]);
        assert_eq!(lint(&project, "api.yaml", None).status, GateStatus::ExecutionError);
    }

    #[test]
    fn a_finding_in_a_referenced_file_points_at_that_file() {
        let spec = format!("{}paths:\n  /pets:\n    $ref: 'paths.yaml'\n", CLEAN.replace("paths: {}\n", ""));
        let paths = "get:\n  responses:\n    '200':\n      description: ok\n";
        let project = project("ref", &[("api.yaml", &spec), ("paths.yaml", paths)]);
        let result = lint(&project, "api.yaml", None);
        let visible = result.findings.visible(crate::domain::finding::SeverityThreshold::Info);
        assert!(visible.items.iter().any(|finding| finding.file.as_deref() == Some("paths.yaml")), "{:?}", result.summary);
    }

    #[test]
    fn a_disabled_spec_option_refuses_to_run() {
        let gates = OpenApiNativeGates::new(
            Rc::new(bundled_toolkit()),
            Rc::new(FileSystemRuleConfigurations),
            Rc::new(crate::infrastructure::process::ProcessCommandExecutor),
            Box::new(Unreachable),
        );
        let result = gates.create(&GateConfiguration { gate_type: "openapi-lint".to_owned(), ..GateConfiguration::simple("lint", true, &[]) }, &Focus::Project).execute(&project("none", &[]));
        assert_eq!(result.status, GateStatus::ExecutionError);
    }
}
