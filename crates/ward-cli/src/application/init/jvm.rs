//! The gates init offers a Maven or Gradle project and the presets that select them.

use crate::domain::init::{GateOption, Preset};
use crate::domain::project::{BuildTool, Framework, Project};

const STANDARD: [&str; 3] = ["compile", "tests", "coverage"];
const STRICT: [&str; 5] = ["compile", "tests", "coverage", "build-policy", "mutation"];
const STANDARD_COVERAGE: u32 = 70;
const STRICT_COVERAGE: u32 = 85;
const STRICT_BRANCHES: u32 = 75;
const CUSTOM_COVERAGE: u32 = 80;
const GRADLE_MUTATION: u32 = 60;
const ANDROID_COVERAGE: u32 = 80;
const ANDROID_GATES: [&str; 3] = ["android-lint", "android-unit-test", "android-coverage"];
const COVERAGE_NOTE: &str = " (the minimum is configured in ward.toml; the build writes the JaCoCo XML report.)";

/// What the gate commands depend on besides the project.
pub struct JvmTools<'a> {
    pub project: &'a Project,
    pub preset: Option<Preset>,
    /// Whether the wrapper or the build tool on the path can run the gates.
    pub available: bool,
    /// Whether a release tag is reachable from `HEAD`, which api-compat compares against.
    pub release_tag: bool,
}

impl JvmTools<'_> {
    fn gradle(&self) -> bool {
        self.project.build_tool == BuildTool::Gradle
    }

    fn availability(&self) -> String {
        let name = if self.gradle() { "Gradle" } else { "Maven" };
        if self.available { format!("{name} command available: {}", self.project.build_executable()) } else { format!("{name} is unavailable; install {name} or add a {name} Wrapper before running this gate.") }
    }

    fn option(&self, id: &str, gradle_task: &str, maven_task: &str, note: &str, settings: Vec<(String, String)>) -> GateOption {
        let task = if self.gradle() { gradle_task } else { maven_task };
        let command = vec![self.project.build_executable().to_owned(), task.to_owned()];
        GateOption { id: id.to_owned(), command, available: self.available, availability: format!("{}{note}", self.availability()), settings }
    }

    /// The analysis gates, then the policy gates, in the order init offers them.
    pub fn gates(&self) -> Vec<GateOption> {
        let mut gates = vec![
            self.option("tests", "test", "test", "", Vec::new()),
            self.option("compile", "classes", "compile", "", Vec::new()),
            self.option("coverage", "jacocoTestReport", "jacoco:report", COVERAGE_NOTE, self.coverage()),
            self.option("mutation", "pitest", "pitest:mutationCoverage", "", self.mutation()),
        ];
        // An Android root build has no JaCoCo task, so AGP's own gates replace the coverage gate.
        if self.project.framework == Framework::Android {
            gates.retain(|gate| gate.id != "coverage");
            gates.push(self.option("android-lint", "lintDebug", "lintDebug", "", Vec::new()));
            gates.push(self.option("android-unit-test", "testDebugUnitTest", "testDebugUnitTest", "", Vec::new()));
            gates.push(self.option("android-coverage", "createDebugUnitTestCoverageReport", "createDebugUnitTestCoverageReport", "", vec![("minimum".to_owned(), ANDROID_COVERAGE.to_string())]));
        }
        gates.push(GateOption::native("build-policy", ""));
        if self.release_tag {
            gates.push(GateOption::native("api-compat", "compares sources with the latest release tag; needs full Git history and tags"));
        }
        gates.push(self.option("command", "test", "test", " (customize the command in ward.toml after initialization.)", Vec::new()));
        gates
    }

    fn coverage(&self) -> Vec<(String, String)> {
        let line = match self.preset {
            None => CUSTOM_COVERAGE,
            Some(Preset::Standard) => STANDARD_COVERAGE,
            Some(_) => STRICT_COVERAGE,
        };
        let mut settings = vec![("minimum".to_owned(), line.to_string())];
        if Preset::strict_gates(self.preset) {
            settings.push(("minimum-branches".to_owned(), STRICT_BRANCHES.to_string()));
        }
        settings
    }

    /// The Gradle PIT plugin has no threshold of its own, so ward.toml holds the preset's.
    fn mutation(&self) -> Vec<(String, String)> {
        if self.gradle() && Preset::strict_gates(self.preset) { vec![("minimum".to_owned(), GRADLE_MUTATION.to_string())] } else { Vec::new() }
    }
}

/// The gates a preset selects for a JVM project.
pub fn preset_gates(preset: Preset, framework: Framework) -> Vec<&'static str> {
    let gates = if Preset::strict_gates(Some(preset)) { STRICT.to_vec() } else { STANDARD.to_vec() };
    if framework != Framework::Android {
        return gates;
    }
    gates.into_iter().filter(|gate| *gate != "coverage").chain(ANDROID_GATES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{Framework, Language};
    use std::path::PathBuf;

    fn ids_and_commands(project: &Project, preset: Option<Preset>) -> Vec<String> {
        JvmTools { project, preset, available: true, release_tag: false }.gates().iter().map(|gate| format!("{} {}", gate.id, gate.command.join(" "))).collect()
    }

    #[test]
    fn commands_follow_the_build_tool_and_the_preset() {
        let maven = Project::new(PathBuf::from("/p"), Language::Java, BuildTool::Maven, Framework::None);
        assert_eq!(ids_and_commands(&maven, None), ["tests mvn test", "compile mvn compile", "coverage mvn jacoco:report", "mutation mvn pitest:mutationCoverage", "build-policy ", "command mvn test"]);
        let gradle = Project { wrapper: true, ..Project::new(PathBuf::from("/p"), Language::Java, BuildTool::Gradle, Framework::None) };
        let tools = JvmTools { project: &gradle, preset: Some(Preset::Strict), available: true, release_tag: true };
        let gates = tools.gates();
        assert_eq!(gates[1].command, ["./gradlew", "classes"]);
        assert_eq!(gates[2].settings, [("minimum".to_owned(), "85".to_owned()), ("minimum-branches".to_owned(), "75".to_owned())]);
        assert_eq!(gates[3].settings, [("minimum".to_owned(), "60".to_owned())]);
        assert_eq!(gates[5].id, "api-compat");
        assert_eq!(JvmTools { project: &maven, preset: None, available: false, release_tag: false }.gates()[0].availability, "Maven is unavailable; install Maven or add a Maven Wrapper before running this gate.");
        assert_eq!(preset_gates(Preset::Agent, Framework::None).len(), 5);
        assert_eq!(preset_gates(Preset::Standard, Framework::Android), ["compile", "tests", "android-lint", "android-unit-test", "android-coverage"]);
        let android = Project::new(PathBuf::from("/p"), Language::Kotlin, BuildTool::Gradle, Framework::Android);
        assert_eq!(ids_and_commands(&android, None)[2..6], ["mutation gradle pitest", "android-lint gradle lintDebug", "android-unit-test gradle testDebugUnitTest", "android-coverage gradle createDebugUnitTestCoverageReport"]);
    }
}
