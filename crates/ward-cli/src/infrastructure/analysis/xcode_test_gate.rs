//! `xcodebuild-test`: run `xcodebuild test` on the platform of the check, booting an iPhone
//! simulator first for the iOS Simulator, and write a fresh result bundle for `swift-coverage`.

use crate::infrastructure::best_effort::best_effort;
use crate::application::command_gate::CommandQualityGate;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::rc::Rc;

/// Where every run writes its result bundle; `xcodebuild` refuses an existing one.
const RESULT_BUNDLE: &str = ".ward/reports/xcode/tests.xcresult";
const DESTINATION: &str = "-destination";
const NO_RUNTIME: &str = "No iOS simulator runtime is installed. Install one in Xcode > Settings > Components, or run `xcodebuild -downloadPlatform iOS`.";
const LIST_FAILED: &str = "Ward could not list the simulators. Run `xcrun simctl list` to check CoreSimulator.";
const ALREADY_BOOTED: &str = "current state: Booted";

pub struct XcodeTestGate {
    check: GateConfiguration,
    executor: Rc<dyn CommandExecutor>,
}

impl XcodeTestGate {
    pub fn new(check: GateConfiguration, executor: Rc<dyn CommandExecutor>) -> XcodeTestGate {
        XcodeTestGate { check, executor }
    }

    /// The `-destination` value for the platform, or why no simulator is ready.
    fn destination(&self, project: &Project) -> Result<String, String> {
        if self.check.platform.as_deref() == Some("macOS") {
            log::info!("event=xcode-destination gate={} platform=macos", self.check.name);
            return Ok("platform=macOS".to_owned());
        }
        let device = ready_iphone(self.executor.as_ref(), &project.root);
        log::info!("event=xcode-destination gate={} platform=ios-simulator ready={}", self.check.name, device.is_ok());
        device.map(|udid| format!("id={udid}"))
    }

    fn error(&self, command: Vec<String>, summary: String) -> GateResult {
        GateResult { command, exit_code: -1, summary: Some(summary), ..GateResult::new(&self.check.name, GateStatus::ExecutionError) }
    }
}

impl QualityGate for XcodeTestGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let mut arguments = self.check.command.clone();
        if !arguments.iter().any(|token| token == DESTINATION) {
            match self.destination(project) {
                Ok(target) => arguments.extend([DESTINATION.to_owned(), target]),
                Err(problem) => return self.error(arguments, problem),
            }
        }
        let bundle = project.root.join(RESULT_BUNDLE);
        if bundle.exists() && fs::remove_dir_all(&bundle).or_else(|_| fs::remove_file(&bundle)).is_err() {
            return self.error(arguments, format!("Ward could not remove the earlier result bundle {RESULT_BUNDLE}."));
        }
        if let Some(parent) = bundle.parent() {
            best_effort("result-directory-creation-failed", fs::create_dir_all(parent));
        }
        arguments.extend(["-resultBundlePath".to_owned(), RESULT_BUNDLE.to_owned()]);
        CommandQualityGate::new(&self.check.name, Rc::clone(&self.executor), arguments).execute(project)
    }
}

fn simctl(executor: &dyn CommandExecutor, directory: &Path, arguments: &[&str]) -> Option<crate::domain::process::CommandResult> {
    let mut command: Vec<String> = ["xcrun", "simctl"].map(str::to_owned).to_vec();
    command.extend(arguments.iter().map(|argument| (*argument).to_owned()));
    Some(executor.execute(&command, directory))
}

fn list(executor: &dyn CommandExecutor, directory: &Path, arguments: &[&str]) -> Option<Value> {
    let result = simctl(executor, directory, arguments)?;
    if result.execution_error.is_some() || !result.succeeded() {
        return None;
    }
    serde_json::from_str(&result.stdout).ok()
}

/// The numbers of `26.5` as `[26, 5]`; parts that are not numbers count as 0.
fn version(text: &str) -> Vec<u64> {
    text.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// An iPhone of the newest installed iOS runtime, booted; its UDID or why none is ready.
fn ready_iphone(executor: &dyn CommandExecutor, directory: &Path) -> Result<String, String> {
    let (Some(runtimes), Some(devices)) = (list(executor, directory, &["list", "runtimes", "-j"]), list(executor, directory, &["list", "devices", "available", "-j"])) else {
        return Err(LIST_FAILED.to_owned());
    };
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut ios: Vec<(Vec<u64>, String, String)> = runtimes
        .get("runtimes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|runtime| text(runtime, "platform").as_deref() == Some("iOS") && runtime.get("isAvailable").and_then(Value::as_bool) != Some(false))
        .filter_map(|runtime| Some((version(&text(runtime, "version")?), text(runtime, "identifier")?, text(runtime, "name").unwrap_or_default())))
        .collect();
    // The newest runtime first; simctl lists one as available before its files exist, so a boot can fail and the next is tried.
    ios.sort_by(|left, right| right.0.cmp(&left.0));
    if ios.is_empty() {
        return Err(NO_RUNTIME.to_owned());
    }
    let mut failures = Vec::new();
    for (_, identifier, name) in &ios {
        let mut phones: Vec<&Value> = devices
            .get("devices")
            .and_then(|all| all.get(identifier))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|device| device.get("udid").is_some() && device.get("name").is_some() && device.get("isAvailable").and_then(Value::as_bool) != Some(false))
            .filter(|device| text(device, "deviceTypeIdentifier").unwrap_or_default().contains(".iPhone"))
            .collect();
        phones.sort_by_key(|device| text(device, "name"));
        let Some(device) = phones.first() else {
            failures.push(format!("The {name} simulator runtime has no available iPhone. Create one in Xcode > Window > Devices and Simulators, or with `xcrun simctl create`."));
            continue;
        };
        match boot(executor, directory, device) {
            Ok(udid) => return Ok(udid),
            Err(problem) => failures.push(problem),
        }
    }
    Err(failures.swap_remove(0))
}

fn boot(executor: &dyn CommandExecutor, directory: &Path, device: &Value) -> Result<String, String> {
    let udid = device.get("udid").and_then(Value::as_str).unwrap_or_default();
    let name = device.get("name").and_then(Value::as_str).unwrap_or_default();
    if device.get("state").and_then(Value::as_str) != Some("Booted") {
        let boot = simctl(executor, directory, &["boot", udid]).ok_or_else(|| LIST_FAILED.to_owned())?;
        if !boot.succeeded() && !boot.stderr.contains(ALREADY_BOOTED) {
            return Err(format!("The {name} simulator did not boot. Run `xcrun simctl boot {udid}` to see why."));
        }
    }
    let status = simctl(executor, directory, &["bootstatus", udid, "-b"]).ok_or_else(|| LIST_FAILED.to_owned())?;
    if !status.succeeded() {
        return Err(format!("The {name} simulator did not finish booting. {LIST_FAILED}"));
    }
    Ok(udid.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::time::Duration;

    struct Recording(RefCell<Vec<Vec<String>>>);

    impl CommandExecutor for Recording {
        fn execute(&self, command: &[String], _: &Path) -> CommandResult {
            self.0.borrow_mut().push(command.to_vec());
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    fn check(platform: &str, command: &[&str]) -> GateConfiguration {
        GateConfiguration { gate_type: "xcodebuild-test".to_owned(), platform: Some(platform.to_owned()), ..GateConfiguration::simple("xcodebuild-test", true, command) }
    }

    #[test]
    fn the_macos_platform_adds_its_destination_and_a_result_bundle() {
        let executor = Rc::new(Recording(RefCell::new(Vec::new())));
        let project = Project::new(std::env::temp_dir().join(format!("ward-xcode-{}", std::process::id())), Language::Swift, BuildTool::Xcode, Framework::None);
        let result = XcodeTestGate::new(check("macOS", &["xcodebuild", "test"]), executor.clone()).execute(&project);
        assert_eq!(result.status, GateStatus::Passed);
        assert_eq!(executor.0.borrow()[0], ["xcodebuild", "test", "-destination", "platform=macOS", "-resultBundlePath", RESULT_BUNDLE]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(project.root.join(".ward")));
    }

    #[test]
    fn a_destination_in_the_command_is_kept_and_unlistable_simulators_are_an_execution_error() {
        let executor = Rc::new(Recording(RefCell::new(Vec::new())));
        let project = Project::new(PathBuf::from("/nonexistent-ward-xcode"), Language::Swift, BuildTool::Xcode, Framework::None);
        let own = XcodeTestGate::new(check("iOS Simulator", &["xcodebuild", "test", "-destination", "x"]), executor.clone()).execute(&project);
        assert_eq!(own.command, ["xcodebuild", "test", "-destination", "x", "-resultBundlePath", RESULT_BUNDLE]);
        let ios = XcodeTestGate::new(check("iOS Simulator", &["xcodebuild", "test"]), executor).execute(&project);
        assert_eq!((ios.status, ios.summary.as_deref()), (GateStatus::ExecutionError, Some(LIST_FAILED)));
    }
}
