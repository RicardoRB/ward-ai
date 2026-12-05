//! Wires the object graph of the process, explicitly: Rust has no runtime container and the
//! 0.12.x Dagger component is explicit too.

use super::analysis::{CoreNativeGates, EngineNativeGates, FileRuleSelection, FileSystemRuleConfigurations, FileSystemSourceUnits, bundled_catalog, UnavailableNativeGates, python_toolkit};
use super::cli::{self, Environment, Services};
use super::config::TomlConfigurationReader;
use super::format::{EditorConfigFormatTargets, FileSystemSourceFiles};
use super::process::{GitWorkingTree, ProcessAgentRunners, ProcessCommandExecutor};
use super::project::{FilePathExistence, FileSystemProjectInspection};
use super::report::FileReportSink;
use crate::application::analysis::{RuleConfigurationFiles, SourceUnits};
use crate::application::check_service::CheckService;
use crate::application::format::FormatService;
use crate::application::gates::GateFactory;
use crate::application::quality_loop::QualityLoop;
use crate::application::rules::RulesService;
use std::rc::Rc;
use ward_analysis_engine::domain::format::{FormatterEntry, FormatterRegistry};
use ward_frontend::infrastructure::format::python::{PythonFormatSyntax, PythonFormatter};

/// Runs `ward` with the arguments, directory and streams of this process; returns its exit code.
pub fn run_process() -> i32 {
    let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let environment = Environment {
        directory: std::env::current_dir().unwrap_or_default(),
        jobs: std::env::var("WARD_JOBS").ok(),
    };
    let executor = Rc::new(ProcessCommandExecutor);
    let registry = FormatterRegistry::new()
        .with(FormatterEntry { formatter: Box::new(PythonFormatter), syntax: Box::new(PythonFormatSyntax) });
    let format = Rc::new(FormatService::new(
        registry,
        Box::new(EditorConfigFormatTargets::new(executor.clone())),
        Box::new(FileSystemSourceFiles),
        Box::new(FileSystemSourceFiles),
    ));
    let sources: Rc<dyn SourceUnits> = Rc::new(FileSystemSourceUnits::new(executor.clone()));
    let configurations: Rc<dyn RuleConfigurationFiles> = Rc::new(FileSystemRuleConfigurations);
    let rules = RulesService::new(bundled_catalog().0, Rc::clone(&configurations), Box::new(FileRuleSelection));
    let native = EngineNativeGates::new(
        Rc::new(python_toolkit()),
        (sources, configurations),
        Rc::clone(&format),
        Box::new(CoreNativeGates::new(executor.clone(), Box::new(UnavailableNativeGates))),
    );
    let factory = GateFactory::new(executor.clone(), Box::new(native));
    let check = CheckService::new(
        Box::new(FileSystemProjectInspection),
        Box::new(TomlConfigurationReader),
        factory,
        Box::new(FilePathExistence),
    );
    let quality_loop = QualityLoop::new(Box::new(ProcessAgentRunners), Box::new(GitWorkingTree::new(executor)));
    let services = Services { check, quality_loop, rules, format, sink: Box::new(FileReportSink), version: env!("CARGO_PKG_VERSION").to_owned() };
    cli::run(&args, &environment, &services, &mut std::io::stdout().lock(), &mut std::io::stderr().lock())
}
