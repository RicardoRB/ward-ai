//! Init for a SwiftPM package or an Xcode project: it changes no build file, needs macOS and Xcode
//! 26 or newer, finds the Xcode scheme and platform, and retires the SwiftLint files that earlier
//! versions of Ward wrote.

mod layout;

use super::on_path;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::doctor::{xcode_incompatibility, XcodeInspection};
use crate::domain::init::{Approval, BuildFileChange, ConfigTarget, GateOption, Preset, ToolchainSetup, XcodeTarget};
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Project};
use crate::infrastructure::doctor::ProcessXcodeInspection;
use regex::Regex;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MARKERS: [&str; 2] = ["# managed-by: ward", "// managed-by: ward"];
const TOOLS_DIRECTORY: &str = ".ward/swift-tools";

pub struct SwiftSetup {
    executor: Rc<dyn CommandExecutor>,
    xcode: ProcessXcodeInspection,
    /// The Xcode target of the last root read: listing schemes runs xcodebuild, and init asks
    /// for the gates several times per run.
    target: RefCell<Option<(PathBuf, XcodeTarget)>>,
}

impl SwiftSetup {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> SwiftSetup {
        SwiftSetup { xcode: ProcessXcodeInspection::new(executor.clone()), executor, target: RefCell::new(None) }
    }

    /// Why init cannot set the project up on this machine, if anything stops it.
    fn problems(&self, project: &Project) -> Vec<String> {
        if !self.xcode.mac_os() {
            return vec!["Ward sets up Swift projects on macOS only; run ward init on a Mac with Xcode 26.0 or newer.".to_owned()];
        }
        mac_problems(self.xcode.xcode_version(), project)
    }

    fn read_target(&self, project: &Project) -> Result<XcodeTarget, String> {
        let root = &project.root;
        let workspace = named(root, ".xcworkspace")?.into_iter().next();
        let scheme = match &project.xcode_scheme {
            Some(scheme) => {
                log::debug!("event=xcode-scheme source=option");
                scheme.clone()
            }
            None => single_scheme(self.schemes(root, workspace.as_deref())?)?,
        };
        let platform = if mac_os_only(root)? { "macOS" } else { "iOS Simulator" };
        Ok(XcodeTarget { workspace, scheme, platform: platform.to_owned() })
    }

    /// The shared schemes `xcodebuild -list` reports; it also lists the schemes Xcode makes for
    /// each target, which are not the project's.
    fn schemes(&self, root: &Path, workspace: Option<&str>) -> Result<Vec<String>, String> {
        let mut command: Vec<String> = ["xcodebuild", "-list", "-json", "-skipPackageUpdates", "-disableAutomaticPackageResolution"].map(str::to_owned).to_vec();
        match workspace {
            Some(workspace) => command.extend(["-workspace".to_owned(), workspace.to_owned()]),
            None => command.extend(["-project".to_owned(), named(root, ".xcodeproj")?.into_iter().next().ok_or_else(no_xcode)?]),
        }
        // shortcut: no time limit, where 0.12.x stops xcodebuild -list after 120 s; add one when the executor port takes a timeout.
        let result = self.executor.execute(&command, root);
        if result.execution_error.is_some() {
            log::warn!("event=xcode-schemes status=not-run");
            return Err("xcodebuild -list did not finish within 120 seconds (Xcode may be resolving Swift packages); resolve the packages in Xcode first or choose the scheme with --scheme.".to_owned());
        }
        if !result.succeeded() {
            return Err("xcodebuild -list failed; Ward could not read the Xcode schemes.".to_owned());
        }
        let listed: serde_json::Value = serde_json::from_str(&result.stdout).map_err(|_| "xcodebuild -list printed JSON Ward could not read.".to_owned())?;
        let container = listed.get("workspace").filter(|value| !value.is_null()).or_else(|| listed.get("project"));
        let shared = shared_schemes(root)?;
        let schemes = container.and_then(|container| container.get("schemes")).and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(serde_json::Value::as_str);
        Ok(schemes.filter(|scheme| shared.iter().any(|name| name == scheme)).map(str::to_owned).collect())
    }
}

fn no_xcode() -> String {
    "No Xcode project or workspace was found at the project root.".to_owned()
}

fn single_scheme(schemes: Vec<String>) -> Result<String, String> {
    match schemes.as_slice() {
        [] => Err("No shared Xcode scheme was found; share one in Xcode's scheme settings.".to_owned()),
        [only] => Ok(only.clone()),
        many => Err(format!("The project has several Xcode schemes ({}); choose one with --scheme.", many.join(", "))),
    }
}

/// The entries at `root` whose names end in `suffix`, sorted.
fn named(root: &Path, suffix: &str) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(root).map_err(|error| format!("Could not list {}: {error}", root.display()))?;
    let mut names: Vec<String> = entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.ends_with(suffix)).collect();
    names.sort();
    Ok(names)
}

fn shared_schemes(root: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for container in [".xcodeproj", ".xcworkspace"] {
        for name in named(root, container)? {
            let directory = root.join(name).join("xcshareddata/xcschemes");
            let Ok(entries) = fs::read_dir(&directory) else { continue };
            names.extend(entries.flatten().filter_map(|entry| entry.file_name().to_string_lossy().strip_suffix(".xcscheme").map(str::to_owned)));
        }
    }
    Ok(names)
}

/// Whether every `SDKROOT` of the first Xcode project is macOS.
/// What stops init on a Mac: the selected Xcode version, read or not, and a CocoaPods project.
fn mac_problems(xcode_version: Option<String>, project: &Project) -> Vec<String> {
    let mut problems: Vec<String> = match xcode_version {
        None => vec!["Ward cannot read the selected Xcode version; select Xcode 26.0 or newer with xcode-select.".to_owned()],
        Some(version) => xcode_incompatibility(&version).into_iter().collect(),
    };
    if project.build_tool == BuildTool::Xcode && project.root.join("Podfile").is_file() {
        problems.push("Ward does not set up CocoaPods projects; move the dependencies to Swift Package Manager to use Ward with this project.".to_owned());
    }
    problems
}

fn mac_os_only(root: &Path) -> Result<bool, String> {
    let project = named(root, ".xcodeproj")?.into_iter().next().ok_or_else(no_xcode)?;
    let file = root.join(project).join("project.pbxproj");
    let text = fs::read_to_string(&file).map_err(|error| format!("Could not read {}: {error}", file.display()))?;
    let sdks: Vec<String> = Regex::new(r"SDKROOT\s*=\s*([^;\s]+)\s*;").map(|pattern| pattern.captures_iter(&text).map(|found| found[1].to_owned()).collect()).unwrap_or_default();
    Ok(!sdks.is_empty() && sdks.iter().all(|sdk| sdk == "macosx"))
}

fn owned(file: &Path) -> Option<bool> {
    let text = fs::read_to_string(file).ok()?;
    Some(MARKERS.iter().any(|marker| text.starts_with(marker)))
}

/// A SwiftLint file an earlier init wrote: removed when Ward owns it, kept otherwise.
fn retired(targets: &mut Vec<ConfigTarget>, file: PathBuf, name: &str) {
    match owned(&file) {
        Some(true) => targets.push(ConfigTarget::Remove { file, detail: format!("removed: Ward's earlier {name}; the Ward rules replace SwiftLint") }),
        Some(false) => targets.push(ConfigTarget::Keep { file, detail: Some(format!("kept: your {name} is no longer used; Ward runs its Swift rules")) }),
        None => {}
    }
}

impl ToolchainSetup for SwiftSetup {
    fn runner_available(&self, project: &Project) -> bool {
        on_path(project.build_executable())
    }

    fn xcode(&self, project: &Project) -> Result<Option<XcodeTarget>, String> {
        if project.build_tool != BuildTool::Xcode {
            return Ok(None);
        }
        if let Some((_, target)) = self.target.borrow().as_ref().filter(|(root, _)| *root == project.root) {
            return Ok(Some(target.clone()));
        }
        let target = self.read_target(project)?;
        *self.target.borrow_mut() = Some((project.root.clone(), target.clone()));
        Ok(Some(target))
    }

    fn plan_build(&self, project: &Project, _gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        let problems = self.problems(project);
        let action = if problems.is_empty() { FileAction::Unchanged } else { FileAction::Conflict };
        Ok(vec![PlannedFileChange { file: project.root.join("Package.swift"), action, details: problems }])
    }

    fn apply_build(&self, project: &Project, _gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<BuildFileChange, String> {
        match self.problems(project).into_iter().next() {
            Some(problem) => Err(problem),
            None => Ok(BuildFileChange::default()),
        }
    }

    fn config_targets(&self, project: &Project, _preset: Option<Preset>, _gates: &[GateOption]) -> Vec<ConfigTarget> {
        let root = &project.root;
        let mut targets = Vec::new();
        retired(&mut targets, root.join(".swiftlint.yml"), ".swiftlint.yml");
        retired(&mut targets, root.join(".ward/swiftlint-strict.yml"), ".ward/swiftlint-strict.yml");
        let manifest = root.join(TOOLS_DIRECTORY).join("Package.swift");
        if owned(&manifest) == Some(true) {
            // The lock file and build cache belong to that manifest, so they go with it.
            targets.push(ConfigTarget::Remove { file: root.join(TOOLS_DIRECTORY), detail: "removed: Ward's earlier SwiftLint tools package and its build cache".to_owned() });
        } else {
            retired(&mut targets, manifest, "Package.swift");
        }
        targets
    }

    fn architecture(&self, project: &Project, _style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        Ok((layout::target_directories(&project.root), Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_needs_a_readable_xcode_26_and_no_cocoapods() {
        use crate::domain::project::{Framework, Language};
        let root = std::env::temp_dir().join(format!("ward-swift-problems-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create");
        let xcode = Project::new(root.clone(), Language::Swift, BuildTool::Xcode, Framework::None);
        let package = Project::new(root.clone(), Language::Swift, BuildTool::SwiftPm, Framework::None);
        assert_eq!(mac_problems(Some("26.1".into()), &xcode), Vec::<String>::new());
        assert_eq!(mac_problems(None, &xcode), ["Ward cannot read the selected Xcode version; select Xcode 26.0 or newer with xcode-select."]);
        assert_eq!(mac_problems(Some("25.4".into()), &xcode), ["Xcode 25.4 is INCOMPATIBLE; Ward needs Xcode 26.0 or newer."]);
        fs::write(root.join("Podfile"), "").expect("write");
        assert_eq!(mac_problems(Some("26.1".into()), &xcode).len(), 1);
        assert!(mac_problems(Some("26.1".into()), &xcode)[0].starts_with("Ward does not set up CocoaPods projects"));
        assert_eq!(mac_problems(Some("26.1".into()), &package), Vec::<String>::new());
        fs::remove_dir_all(&root).expect("remove");
    }

    #[test]
    fn one_shared_scheme_is_the_one_init_uses() {
        assert_eq!(single_scheme(vec!["App".into()]), Ok("App".to_owned()));
        assert_eq!(single_scheme(Vec::new()), Err("No shared Xcode scheme was found; share one in Xcode's scheme settings.".to_owned()));
        assert_eq!(single_scheme(vec!["A".into(), "B".into()]), Err("The project has several Xcode schemes (A, B); choose one with --scheme.".to_owned()));
    }
}
