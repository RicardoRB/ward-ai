//! Which version of a managed build tool (JaCoCo, PIT) init pins for the project's JDK and build
//! tool, from measured catalog rows, as 0.12.x resolves it.

use crate::domain::project::Project;

pub const MINIMUM_JDK: u32 = 8;
pub const MAXIMUM_JDK: u32 = 25;
const MAVEN: &str = "3.6";
const ANY_GRADLE: &str = "6.1.1";

/// One measured version of a tool and the JDKs and build tool versions it runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub tool: &'static str,
    pub version: &'static str,
    pub minimum_jdk: u32,
    pub maximum_jdk: u32,
    pub minimum_build_tool: &'static str,
}

impl Candidate {
    pub fn runs_on(&self, jdk: u32) -> bool {
        (self.minimum_jdk..=self.maximum_jdk).contains(&jdk)
    }
}

const fn row(tool: &'static str, version: &'static str, minimum_jdk: u32, maximum_jdk: u32, minimum_build_tool: &'static str) -> Candidate {
    Candidate { tool, version, minimum_jdk, maximum_jdk, minimum_build_tool }
}

pub const JACOCO_MAVEN: &str = "jacoco-maven-plugin";
pub const PIT_MAVEN: &str = "pitest-maven";
pub const JACOCO_ENGINE: &str = "jacoco";
pub const PITEST_PLUGIN: &str = "info.solidsoft.pitest";
pub const PITEST_ENGINE: &str = "pitest";

/// The Maven plugins init pins.
pub const MAVEN_CATALOG: [Candidate; 3] = [row(JACOCO_MAVEN, "0.8.13", 8, 25, MAVEN), row(PIT_MAVEN, "1.17.4", 8, 10, MAVEN), row(PIT_MAVEN, "1.30.1", 11, 25, MAVEN)];

/// The Gradle plugins and tool engines init pins.
pub const GRADLE_CATALOG: [Candidate; 5] = [
    row(JACOCO_ENGINE, "0.8.13", 8, 25, ANY_GRADLE),
    row(PITEST_PLUGIN, "1.15.0", 8, 10, "6.4"),
    row(PITEST_PLUGIN, "1.19.0", 11, 25, "8.4"),
    row(PITEST_ENGINE, "1.17.4", 8, 10, "6.4"),
    row(PITEST_ENGINE, "1.30.1", 11, 25, "6.4"),
];

/// What the build tool reports about the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolchainSnapshot {
    pub build_tool_version: Option<String>,
    pub runtime_jdk: Option<u32>,
    /// The Java release the sources target.
    pub release: Option<u32>,
    /// The tools the build already declares, with their versions.
    pub plugins: Vec<(String, String)>,
}

impl ToolchainSnapshot {
    fn plugin(&self, tool: &str) -> Option<&str> {
        self.plugins.iter().find(|(name, _)| name == tool).map(|(_, version)| version.as_str())
    }
}

/// Reads the toolchain of a JVM project, by asking its build tool.
pub trait CompatibilityInspection {
    fn inspect(&self, project: &Project) -> ToolchainSnapshot;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Compatible,
    UpgradeRecommended,
    Unknown,
    Unresolvable,
    UnavailableOnJdk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub tool: String,
    pub current: Option<String>,
    pub selected: Option<String>,
    pub outcome: Outcome,
    pub message: String,
}

impl Finding {
    pub fn changes_version(&self) -> bool {
        self.current.is_some() && self.selected.is_some() && self.current != self.selected
    }
}

/// The finding of each of `tools`, in order.
pub fn resolve(snapshot: &ToolchainSnapshot, catalog: &[Candidate], tools: &[&str]) -> Vec<Finding> {
    tools.iter().map(|tool| resolve_one(snapshot, catalog, tool)).collect()
}

/// The findings, or the messages of those init cannot work with, joined.
pub fn resolved(snapshot: &ToolchainSnapshot, catalog: &[Candidate], tools: &[&str]) -> Result<Vec<Finding>, String> {
    let findings = resolve(snapshot, catalog, tools);
    let mut messages: Vec<&str> = Vec::new();
    for finding in findings.iter().filter(|finding| matches!(finding.outcome, Outcome::Unknown | Outcome::Unresolvable)) {
        if !messages.contains(&finding.message.as_str()) {
            messages.push(&finding.message);
        }
    }
    if messages.is_empty() { Ok(findings) } else { Err(messages.join(" ")) }
}

fn resolve_one(snapshot: &ToolchainSnapshot, catalog: &[Candidate], tool: &str) -> Finding {
    let current = snapshot.plugin(tool).map(str::to_owned);
    let finding = |selected: Option<String>, outcome: Outcome, message: String| Finding { tool: tool.to_owned(), current: current.clone(), selected, outcome, message };
    let candidates: Vec<&Candidate> = catalog.iter().filter(|candidate| candidate.tool == tool).collect();
    if candidates.is_empty() {
        return finding(None, Outcome::Unresolvable, "No compatibility catalog entry exists for this managed tool.".to_owned());
    }
    if let Some(message) = unknown_toolchain(snapshot) {
        return finding(None, Outcome::Unknown, message);
    }
    let (Some(jdk), Some(build_tool)) = (snapshot.runtime_jdk.map(selection_jdk), snapshot.build_tool_version.as_deref()) else {
        return finding(None, Outcome::Unknown, String::new());
    };
    let mut compatible: Vec<&&Candidate> = candidates.iter().filter(|candidate| candidate.runs_on(jdk) && compare_versions(build_tool, candidate.minimum_build_tool).is_ge()).collect();
    compatible.sort_by(|left, right| compare_versions(right.version, left.version));
    let Some(highest) = compatible.first() else {
        return finding(None, Outcome::UnavailableOnJdk, unavailable(tool, &candidates, jdk, build_tool));
    };
    match &current {
        Some(version) if compatible.iter().any(|candidate| candidate.version == version) => finding(Some(version.clone()), Outcome::Compatible, "Existing version is compatible with the detected toolchain.".to_owned()),
        Some(_) => finding(Some(highest.version.to_owned()), Outcome::UpgradeRecommended, "Existing version is incompatible; a compatible upgrade is available.".to_owned()),
        None => finding(Some(highest.version.to_owned()), Outcome::Compatible, "Selected the highest compatible catalog version.".to_owned()),
    }
}

fn unknown_toolchain(snapshot: &ToolchainSnapshot) -> Option<String> {
    if snapshot.build_tool_version.is_none() {
        return Some("Build tool version could not be determined; install Maven or Gradle, or provide a wrapper.".to_owned());
    }
    let Some(jdk) = snapshot.runtime_jdk else {
        return Some("Runtime JDK could not be determined; the build tool did not report a Java version.".to_owned());
    };
    let release = snapshot.release.unwrap_or(jdk);
    (release > jdk).then(|| format!("Java release {release} is above the runtime JDK {jdk}; run the build on JDK {release} or later."))
}

fn unavailable(tool: &str, candidates: &[&Candidate], jdk: u32, build_tool: &str) -> String {
    let on_jdk: Vec<&&Candidate> = candidates.iter().filter(|candidate| candidate.runs_on(jdk)).collect();
    match on_jdk.iter().map(|candidate| candidate.minimum_build_tool).min_by(|left, right| compare_versions(left, right)) {
        Some(minimum) => format!("{tool} needs build tool version {minimum}+ on JDK {jdk}; this project uses {build_tool}"),
        None => format!("{tool} needs JDK {}+; this project builds on JDK {jdk}", candidates.iter().map(|candidate| candidate.minimum_jdk).min().unwrap_or(MINIMUM_JDK)),
    }
}

/// For each `(gate, tools)`, the first tool whose pinned version is a catalog row that does not run
/// on `jdk`, as `(gate, reason)`.
pub fn unsupported_pins(plugins: &[(String, String)], catalog: &[Candidate], tools_by_gate: &[(&str, &[&str])], jdk: u32) -> Vec<(String, String)> {
    let pinned = |tool: &str| plugins.iter().find(|(name, _)| name == tool).and_then(|(_, version)| catalog.iter().find(|row| row.tool == tool && row.version == version));
    tools_by_gate
        .iter()
        .filter_map(|(gate, tools)| {
            let row = tools.iter().filter_map(|tool| pinned(tool)).find(|row| !row.runs_on(selection_jdk(jdk)))?;
            Some(((*gate).to_owned(), format!("{} {} runs on JDK {} to {}; this project builds on JDK {jdk}", row.tool, row.version, row.minimum_jdk, row.maximum_jdk)))
        })
        .collect()
}

/// The JDK whose catalog rows apply: Ward configures a newer JDK as the newest it supports.
pub fn selection_jdk(jdk: u32) -> u32 {
    jdk.min(MAXIMUM_JDK)
}

/// The warning for a JDK Ward does not support.
pub fn java_warning(jdk: u32) -> Option<String> {
    if jdk > MAXIMUM_JDK {
        return Some(format!("Ward has not been tested on JDK {jdk} and does not support it; it is configured as JDK 25."));
    }
    (jdk < MINIMUM_JDK).then(|| format!("Ward supports Java 8 to 25; the project builds on JDK {jdk}, and Ward may not work with it."))
}

/// Compares the numeric parts of two dotted versions, such as `3.9.11` and `3.6`.
pub fn compare_versions(left: &str, right: &str) -> std::cmp::Ordering {
    let parts = |version: &str| -> Vec<u64> { version.split(['.', '-']).map(|part| part.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect() };
    let (left, right) = (parts(left), parts(right));
    (0..left.len().max(right.len())).map(|index| left.get(index).unwrap_or(&0).cmp(right.get(index).unwrap_or(&0))).find(|order| order.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_row_outside_the_jdk_range_is_reported_per_gate() {
        let plugins = vec![(PIT_MAVEN.to_owned(), "1.17.4".to_owned()), (JACOCO_MAVEN.to_owned(), "0.8.13".to_owned())];
        let gates: [(&str, &[&str]); 2] = [("coverage", &[JACOCO_MAVEN]), ("mutation", &[PIT_MAVEN])];
        assert_eq!(unsupported_pins(&plugins, &MAVEN_CATALOG, &gates, 21), [("mutation".to_owned(), "pitest-maven 1.17.4 runs on JDK 8 to 10; this project builds on JDK 21".to_owned())]);
        assert!(unsupported_pins(&plugins, &MAVEN_CATALOG, &gates, 8).is_empty());
    }

    fn snapshot(build_tool: &str, jdk: u32) -> ToolchainSnapshot {
        ToolchainSnapshot { build_tool_version: Some(build_tool.to_owned()), runtime_jdk: Some(jdk), release: Some(jdk.min(21)), plugins: Vec::new() }
    }

    #[test]
    fn picks_the_highest_row_the_toolchain_runs() {
        let findings = resolve(&snapshot("3.9.11", 25), &MAVEN_CATALOG, &[JACOCO_MAVEN, PIT_MAVEN]);
        assert_eq!(findings.iter().map(|finding| finding.selected.as_deref()).collect::<Vec<_>>(), [Some("0.8.13"), Some("1.30.1")]);
        assert_eq!(resolve(&snapshot("3.9.11", 9), &MAVEN_CATALOG, &[PIT_MAVEN])[0].selected.as_deref(), Some("1.17.4"));
        let old_gradle = resolve(&snapshot("8.3", 21), &GRADLE_CATALOG, &[PITEST_PLUGIN]);
        assert_eq!((old_gradle[0].outcome, old_gradle[0].message.as_str()), (Outcome::UnavailableOnJdk, "info.solidsoft.pitest needs build tool version 8.4+ on JDK 21; this project uses 8.3"));
        let pinned = ToolchainSnapshot { plugins: vec![(PIT_MAVEN.to_owned(), "1.17.4".to_owned())], ..snapshot("3.9.11", 21) };
        assert!(resolve(&pinned, &MAVEN_CATALOG, &[PIT_MAVEN])[0].changes_version());
    }

    #[test]
    fn an_unknown_toolchain_stops_init() {
        let none = ToolchainSnapshot::default();
        assert_eq!(resolved(&none, &MAVEN_CATALOG, &[JACOCO_MAVEN, PIT_MAVEN]), Err("Build tool version could not be determined; install Maven or Gradle, or provide a wrapper.".to_owned()));
        let above = ToolchainSnapshot { release: Some(25), ..snapshot("3.9.11", 21) };
        assert_eq!(resolved(&above, &MAVEN_CATALOG, &[JACOCO_MAVEN]), Err("Java release 25 is above the runtime JDK 21; run the build on JDK 25 or later.".to_owned()));
        assert_eq!(java_warning(26).as_deref(), Some("Ward has not been tested on JDK 26 and does not support it; it is configured as JDK 25."));
        assert_eq!(java_warning(17), None);
        assert!(compare_versions("3.10.2", "3.6").is_gt());
    }
}
