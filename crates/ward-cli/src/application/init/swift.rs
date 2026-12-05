//! The gates init offers a SwiftPM package or an Xcode project and the presets that select them.

use crate::domain::init::{GateOption, Preset, XcodeTarget};

const STANDARD: [&str; 4] = ["swift-build", "swift-test", "xcodebuild-test", "swift-coverage"];
const SWIFTPM_STRICT_FLAGS: [&str; 4] = ["-Xswiftc", "-warnings-as-errors", "-Xswiftc", "-strict-concurrency=complete"];
const XCODE_STRICT_SETTINGS: [&str; 2] = ["SWIFT_TREAT_WARNINGS_AS_ERRORS=YES", "SWIFT_STRICT_CONCURRENCY=complete"];
const XCRESULT: &str = ".ward/reports/xcode/tests.xcresult";

/// What the gate commands depend on: the Xcode scheme, or none for a package.
pub struct SwiftTools {
    pub preset: Option<Preset>,
    pub available: bool,
    pub xcode: Option<XcodeTarget>,
}

impl SwiftTools {
    fn strict(&self) -> bool {
        Preset::strict_gates(self.preset)
    }

    fn swiftpm(&self, command: &[&str]) -> Vec<String> {
        let flags: &[&str] = if self.strict() { &SWIFTPM_STRICT_FLAGS } else { &[] };
        command.iter().chain(flags).map(|argument| (*argument).to_owned()).collect()
    }

    fn option(&self, id: &str, command: Vec<String>, settings: Vec<(String, String)>) -> GateOption {
        let name = if self.xcode.is_some() { "Xcode" } else { "SwiftPM" };
        let availability = if self.available { format!("{name} command available.") } else { format!("{name} is unavailable; install Xcode 26 or newer before running this gate.") };
        GateOption { id: id.to_owned(), command, available: self.available, availability, settings }
    }

    /// The test gates of the build tool, then the coverage gate.
    pub fn gates(&self) -> Vec<GateOption> {
        let (mut gates, coverage) = match &self.xcode {
            Some(xcode) => {
                let mut command: Vec<String> = vec!["xcodebuild".into(), "test".into()];
                if let Some(workspace) = &xcode.workspace {
                    command.extend(["-workspace".into(), workspace.clone()]);
                }
                command.extend(["-scheme".into(), xcode.scheme.clone(), "-enableCodeCoverage".into(), "YES".into()]);
                if self.strict() {
                    command.extend(XCODE_STRICT_SETTINGS.map(str::to_owned));
                }
                let test = self.option("xcodebuild-test", command, vec![("platform".to_owned(), xcode.platform.clone())]);
                (vec![test], ["xcrun", "xccov", "view", "--report", "--json", XCRESULT].map(str::to_owned).to_vec())
            }
            None => (
                vec![self.option("swift-build", self.swiftpm(&["swift", "build", "--build-tests"]), Vec::new()), self.option("swift-test", self.swiftpm(&["swift", "test", "--enable-code-coverage"]), Vec::new())],
                self.swiftpm(&["swift", "test", "--show-codecov-path"]),
            ),
        };
        let minimum = if self.strict() { "85" } else { "80" };
        gates.push(self.option("swift-coverage", coverage, vec![("minimum".to_owned(), minimum.to_owned())]));
        gates
    }
}

/// The gates a preset selects: those of the build tool, the same for every preset.
pub fn preset_gates(xcode: bool) -> Vec<&'static str> {
    let others: &[&str] = if xcode { &["swift-build", "swift-test"] } else { &["xcodebuild-test"] };
    STANDARD.into_iter().filter(|gate| !others.contains(gate)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_and_an_xcode_project_get_their_own_commands() {
        let package = SwiftTools { preset: Some(Preset::Strict), available: true, xcode: None }.gates();
        assert_eq!(package[2].command.join(" "), "swift test --show-codecov-path -Xswiftc -warnings-as-errors -Xswiftc -strict-concurrency=complete");
        assert_eq!(package[2].settings, [("minimum".to_owned(), "85".to_owned())]);
        let xcode = XcodeTarget { workspace: Some("App.xcworkspace".into()), scheme: "App".into(), platform: "iOS Simulator".into() };
        let gates = SwiftTools { preset: None, available: false, xcode: Some(xcode) }.gates();
        assert_eq!(gates[0].command.join(" "), "xcodebuild test -workspace App.xcworkspace -scheme App -enableCodeCoverage YES");
        assert_eq!(gates[0].availability, "Xcode is unavailable; install Xcode 26 or newer before running this gate.");
        assert_eq!(preset_gates(true), ["xcodebuild-test", "swift-coverage"]);
        assert_eq!(preset_gates(false), ["swift-build", "swift-test", "swift-coverage"]);
    }
}
