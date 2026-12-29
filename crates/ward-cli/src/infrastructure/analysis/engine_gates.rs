//! The native gates that run on the rule engine and the formatter; every other native type goes to
//! the gates behind it.

use crate::application::analysis::{AnalysisGate, ProjectReads, RuleToolkit};
use crate::application::format::{FormatGate, FormatService};
use crate::application::gates::NativeGates;
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::QualityGate;
use std::rc::Rc;

/// The seam of the native gates: `others` receives every gate type this struct does not run
/// (`secrets`, `vulnerabilities`, `dependency-trust`, `license`, ...). #1055 replaces
/// `UnavailableNativeGates` in `bootstrap.rs` with its own `NativeGates`; nothing else changes.
pub struct EngineNativeGates {
    toolkit: Rc<RuleToolkit>,
    files: ProjectReads,
    format: Rc<FormatService>,
    others: Box<dyn NativeGates>,
}

impl EngineNativeGates {
    pub fn new(
        toolkit: Rc<RuleToolkit>,
        files: ProjectReads,
        format: Rc<FormatService>,
        others: Box<dyn NativeGates>,
    ) -> EngineNativeGates {
        EngineNativeGates { toolkit, files, format, others }
    }
}

impl NativeGates for EngineNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        match check.gate_type.as_str() {
            "ward" => Box::new(AnalysisGate::new(
                &check.name,
                check.analysis.clone(),
                focus,
                Rc::clone(&self.toolkit),
                (Rc::clone(&self.files.sources), Rc::clone(&self.files.configurations)),
            )
            .with_manifests(Rc::clone(&self.files.manifests))),
            "ward-format" => Box::new(FormatGate::new(&check.name, Rc::clone(&self.format), focus.paths())),
            _ => self.others.create(check, focus),
        }
    }
}
