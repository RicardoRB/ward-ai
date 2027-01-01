//! The stand-in for every native gate until its crate exists (#1042, #1044, #1045, #1055).

use crate::application::gates::NativeGates;
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;

#[derive(Default)]
pub struct UnavailableNativeGates;

impl NativeGates for UnavailableNativeGates {
    fn create(&self, check: &GateConfiguration, _focus: &Focus) -> Box<dyn QualityGate> {
        Box::new(UnavailableGate { name: check.name.clone(), gate_type: check.gate_type.clone() })
    }
}

struct UnavailableGate {
    name: String,
    gate_type: String,
}

impl QualityGate for UnavailableGate {
    fn name(&self) -> &str {
        &self.name
    }

    /// Unavailable fails the report: a gate that did not run must not look like a pass.
    fn execute(&self, _: &Project) -> GateResult {
        let message = format!(
            "Gate '{}' ({}) is not available in the Rust build yet; the 0.12.x jar runs it.",
            self.name, self.gate_type
        );
        GateResult { stderr: message.clone(), summary: Some(message), ..GateResult::new(&self.name, GateStatus::Unavailable) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;

    #[test]
    fn a_native_gate_is_unavailable_and_says_why() {
        let check = GateConfiguration { gate_type: "ward".to_owned(), ..GateConfiguration::simple("lint", true, &[]) };
        let gate = UnavailableNativeGates.create(&check, &Focus::Analyse(vec!["a.py".to_owned()]));
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        let result = gate.execute(&project);
        assert_eq!((gate.name(), result.status), ("lint", GateStatus::Unavailable));
        assert_eq!(result.summary.as_deref(), Some("Gate 'lint' (ward) is not available in the Rust build yet; the 0.12.x jar runs it."));
        assert_eq!(result.stderr, result.summary.unwrap());
    }
}
