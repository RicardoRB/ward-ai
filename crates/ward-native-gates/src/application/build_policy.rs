//! The `build-policy` gate: the rules of the build files, in the order the settings name them.

use crate::domain::build_policy::{check, BuildFiles, BuildPolicyInput, BuildRule};
use crate::domain::dependency::DependencySource;
use crate::domain::gate::{Finding, GateOutcome, Severity};
use crate::domain::project::Project;
use std::collections::HashMap;

const TOOL: &str = "build-policy";

/// A rule to run: as a warning or an error, with its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPolicySetting {
    pub rule: BuildRule,
    pub warning: bool,
    pub options: HashMap<String, String>,
}

pub struct BuildPolicyGate<'a> {
    pub name: String,
    pub files: &'a dyn BuildFiles,
    pub inventory: &'a dyn DependencySource,
}

impl BuildPolicyGate<'_> {
    pub fn findings(&self, project: &Project, settings: &[BuildPolicySetting]) -> Result<Vec<Finding>, String> {
        log::debug!("event=build-policy-start rules={}", settings.len());
        let model = self.files.read(&project.root).map_err(|error| error.0)?;
        log::debug!("event=build-policy-read declarations={} tools={}", model.declarations.len(), model.tools.len());
        let inventory = || self.inventory.read(project);
        let mut findings = Vec::new();
        for setting in settings {
            let input = BuildPolicyInput { model: &model, inventory: &inventory, options: &setting.options };
            for found in check(setting.rule, &input).map_err(|error| error.to_string())? {
                let severity = if setting.warning { Severity::Warning } else { Severity::Error };
                let line = u32::try_from(found.line).ok().filter(|line| *line > 0);
                findings.push(Finding {
                    gate: self.name.clone(),
                    tool: TOOL.to_owned(),
                    rule: found.rule.id(),
                    severity,
                    message: found.message,
                    file: Some(found.file),
                    line,
                    column: None,
                });
            }
        }
        log::debug!("event=build-policy-done findings={}", findings.len());
        Ok(findings)
    }

    pub fn execute(&self, project: &Project, settings: &[BuildPolicySetting]) -> GateOutcome {
        match self.findings(project, settings) {
            Ok(findings) => GateOutcome::of_findings(&self.name, &format!("{} rule(s)", settings.len()), findings),
            Err(message) => GateOutcome::execution_error(&self.name, &message),
        }
    }
}
