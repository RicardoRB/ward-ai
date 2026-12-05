//! Wires the object graph of the process, explicitly: Rust has no runtime container and the
//! 0.12.x Dagger component is explicit too.

use super::analysis::UnavailableNativeGates;
use super::cli::{self, Environment, Services};
use super::config::TomlConfigurationReader;
use super::format::{EditorConfigFormatTargets, FileSystemSourceFiles};
use super::process::ProcessCommandExecutor;
use super::project::{FilePathExistence, FileSystemProjectInspection};
use super::report::FileReportSink;
use crate::application::check_service::CheckService;
use crate::application::format::FormatService;
use crate::application::gates::GateFactory;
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
    let factory = GateFactory::new(executor.clone(), Box::new(UnavailableNativeGates));
    let check = CheckService::new(
        Box::new(FileSystemProjectInspection),
        Box::new(TomlConfigurationReader),
        factory,
        Box::new(FilePathExistence),
    );
    let registry = FormatterRegistry::new()
        .with(FormatterEntry { formatter: Box::new(PythonFormatter), syntax: Box::new(PythonFormatSyntax) });
    let format = FormatService::new(
        registry,
        Box::new(EditorConfigFormatTargets::new(executor)),
        Box::new(FileSystemSourceFiles),
        Box::new(FileSystemSourceFiles),
    );
    let services = Services { check, format, sink: Box::new(FileReportSink), version: env!("CARGO_PKG_VERSION").to_owned() };
    cli::run(&args, &environment, &services, &mut std::io::stdout().lock(), &mut std::io::stderr().lock())
}
