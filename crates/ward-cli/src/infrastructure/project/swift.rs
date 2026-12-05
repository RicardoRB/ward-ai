//! A Swift project's build tool and target Swift version, from the listing of its directory.

use crate::domain::project::{BuildTool, Framework, Language, Project};
use regex::Regex;
use std::fs;
use std::path::Path;

const PACKAGE_SWIFT: &str = "Package.swift";
const DEFAULT_SWIFT_VERSION: &str = "6.2";
const TUIST_FILES: [&str; 2] = ["Project.swift", "Workspace.swift"];
const XCODEGEN_FILE: &str = "project.yml";

/// The Swift project at `dir`, whose entries are `names`, or none without a Swift marker. A
/// `Podfile` is reported as the wrapper flag.
pub fn project_at(dir: &Path, names: &[String]) -> Option<Project> {
    let tool = build_tool(dir, names)?;
    Some(Project {
        wrapper: names.iter().any(|name| name == "Podfile"),
        language_version: version(dir, names, tool),
        ..Project::new(dir.to_path_buf(), Language::Swift, tool, Framework::None)
    })
}

/// The first rule that matches decides: Xcode, SwiftPM, Tuist, then XcodeGen.
fn build_tool(dir: &Path, names: &[String]) -> Option<BuildTool> {
    let has = |wanted: &str| names.iter().any(|name| name == wanted);
    if names.iter().any(|name| is_xcode_bundle(dir, name)) {
        Some(BuildTool::Xcode)
    } else if has(PACKAGE_SWIFT) {
        Some(BuildTool::SwiftPm)
    } else if TUIST_FILES.iter().any(|file| has(file)) {
        Some(BuildTool::Tuist)
    } else {
        has(XCODEGEN_FILE).then_some(BuildTool::XcodeGen)
    }
}

fn is_xcode_bundle(dir: &Path, name: &str) -> bool {
    (name.ends_with(".xcodeproj") || name.ends_with(".xcworkspace")) && dir.join(name).is_dir()
}

fn version(dir: &Path, names: &[String], tool: BuildTool) -> String {
    let declared = match tool {
        BuildTool::SwiftPm => tools_version(&dir.join(PACKAGE_SWIFT)),
        BuildTool::Xcode => build_setting_version(dir, names),
        _ => None,
    };
    declared.unwrap_or_else(|| DEFAULT_SWIFT_VERSION.to_owned())
}

fn tools_version(manifest: &Path) -> Option<String> {
    let pattern = Regex::new(r"swift-tools-version\s*:\s*(\d+\.\d+)").expect("tools version pattern");
    let text = fs::read_to_string(manifest).unwrap_or_default();
    pattern.captures(&text).map(|found| found[1].to_owned())
}

/// The highest `SWIFT_VERSION` in the first Xcode project; Ward never edits the file.
fn build_setting_version(dir: &Path, names: &[String]) -> Option<String> {
    let mut projects: Vec<&String> = names.iter().filter(|name| name.ends_with(".xcodeproj")).collect();
    projects.sort();
    let project = projects.first()?;
    let pattern = Regex::new(r#"SWIFT_VERSION\s*=\s*"?(\d{1,9})\.(\d{1,9})"?\s*;"#).expect("swift version pattern");
    let text = fs::read_to_string(dir.join(project).join("project.pbxproj")).unwrap_or_default();
    pattern
        .captures_iter(&text)
        .filter_map(|found| Some((found[1].parse::<u64>().ok()?, found[2].parse::<u64>().ok()?)))
        .max()
        .map(|(major, minor)| format!("{major}.{minor}"))
}
