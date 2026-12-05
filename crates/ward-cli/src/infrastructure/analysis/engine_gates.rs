//! The native gates that run on the rule engine and the formatter; every other native type goes to
//! the gates behind it.

use crate::application::analysis::{AnalysisGate, RuleConfigurationFiles, RuleToolkit, SourceUnits};
use crate::application::format::{FormatGate, FormatService};
use crate::application::gates::NativeGates;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::QualityGate;
use std::rc::Rc;

/// The seam of the native gates: `others` receives every gate type this struct does not run
/// (`secrets`, `vulnerabilities`, `dependency-trust`, `license`, ...). #1055 replaces
/// `UnavailableNativeGates` in `bootstrap.rs` with its own `NativeGates`; nothing else changes.
pub struct EngineNativeGates {
    toolkit: Rc<RuleToolkit>,
    sources: Rc<dyn SourceUnits>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    format: Rc<FormatService>,
    others: Box<dyn NativeGates>,
}

impl EngineNativeGates {
    pub fn new(
        toolkit: Rc<RuleToolkit>,
        files: (Rc<dyn SourceUnits>, Rc<dyn RuleConfigurationFiles>),
        format: Rc<FormatService>,
        others: Box<dyn NativeGates>,
    ) -> EngineNativeGates {
        EngineNativeGates { toolkit, sources: files.0, configurations: files.1, format, others }
    }
}

impl NativeGates for EngineNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &[String]) -> Box<dyn QualityGate> {
        match check.gate_type.as_str() {
            "ward" => Box::new(AnalysisGate::new(
                &check.name,
                check.analysis.clone(),
                focus,
                Rc::clone(&self.toolkit),
                (Rc::clone(&self.sources), Rc::clone(&self.configurations)),
            )),
            "ward-format" => Box::new(FormatGate::new(&check.name, Rc::clone(&self.format), focus)),
            _ => self.others.create(check, focus),
        }
    }
}
