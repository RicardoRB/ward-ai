//! The tool versions a Maven or Gradle build file pins that its JDK cannot run, for `ward doctor`.

use super::{catalog, gate_tools, gradle_plugins, maven_plugins, script_file};
use crate::domain::doctor::PinnedTools;
use crate::domain::init::compatibility::unsupported_pins;
use crate::domain::project::{BuildTool, Project};
use std::fs;

/// The gates whose tools init pins, in build file order.
const PINNED_GATES: [&str; 2] = ["coverage", "mutation"];

/// Reads the pinned versions from the build file.
pub struct BuildFilePins;

impl PinnedTools for BuildFilePins {
    fn unsupported(&self, project: &Project, gates: &[String], jdk: u32) -> Vec<(String, String)> {
        let maven = project.build_tool == BuildTool::Maven;
        let build = if maven { fs::read_to_string(project.root.join("pom.xml")).ok() } else { script_file(&project.root).and_then(|file| fs::read_to_string(file).ok()) };
        let Some(build) = build else { return Vec::new() };
        let plugins = if maven { maven_plugins(&build) } else { gradle_plugins(&build) };
        let by_gate: Vec<(&str, &[&str])> = PINNED_GATES.into_iter().filter(|gate| gates.iter().any(|configured| configured == gate)).map(|gate| (gate, gate_tools(project.build_tool, gate))).collect();
        unsupported_pins(&plugins, catalog(project.build_tool), &by_gate, jdk)
    }
}
