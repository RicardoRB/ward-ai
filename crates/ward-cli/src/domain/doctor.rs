//! What `ward doctor` reports, the facts it reads from the machine, and the version limits of the
//! toolchains Ward supports.

use crate::domain::project::{BuildTool, Project};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// How serious a diagnostic finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warning,
    Error,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "OK",
            Status::Warning => "WARNING",
            Status::Error => "ERROR",
        }
    }
}

/// One diagnostic result: what was checked, how serious it is, and what was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub name: String,
    pub status: Status,
    pub message: String,
}

impl Finding {
    pub fn new(name: &str, status: Status, message: &str) -> Finding {
        Finding { name: name.to_owned(), status, message: message.to_owned() }
    }

    pub fn ok(name: &str, message: &str) -> Finding {
        Finding::new(name, Status::Ok, message)
    }

    pub fn warning(name: &str, message: &str) -> Finding {
        Finding::new(name, Status::Warning, message)
    }

    pub fn error(name: &str, message: &str) -> Finding {
        Finding::new(name, Status::Error, message)
    }
}

/// The executables found on the path and the prerequisite markers of one project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvironmentFacts {
    pub executables: BTreeSet<String>,
    pub values: BTreeMap<String, String>,
}

impl EnvironmentFacts {
    pub fn has_executable(&self, name: &str) -> bool {
        self.executables.contains(name)
    }

    /// Whether the boolean marker `name` is `true`.
    pub fn flag(&self, name: &str) -> bool {
        self.values.get(name).is_some_and(|value| value == "true")
    }

    /// The text of marker `name`, empty when it is absent.
    pub fn value(&self, name: &str) -> &str {
        self.values.get(name).map_or("", String::as_str)
    }
}

/// Reads the executables and markers of the machine and the project.
pub trait EnvironmentInspection {
    fn inspect(&self, root: &Path) -> EnvironmentFacts;

    /// The `core.hooksPath` of the repository when it names a folder that does not exist.
    fn missing_hooks_path(&self, root: &Path) -> Option<String>;
}

/// The JDK that runs a JVM project's build, as the build tool reports it.
pub trait RuntimeJdk {
    fn runtime_jdk(&self, project: &Project) -> Option<u32>;
}

/// The tool versions a JVM build file pins that do not run on its JDK.
pub trait PinnedTools {
    /// `(gate, reason)` for each of `gates` whose pinned tool does not run on `jdk`.
    fn unsupported(&self, project: &Project, gates: &[String], jdk: u32) -> Vec<(String, String)>;
}

/// The operating system and the selected Xcode, for Swift projects.
pub trait XcodeInspection {
    fn mac_os(&self) -> bool;
    fn xcode_version(&self) -> Option<String>;
}

/// The newest released Ward version, as `x.y.z`; none when it cannot be read.
pub trait ReleaseLookup {
    fn latest(&self) -> Option<String>;
}

/// The last automatic update lookup: when it ran, in seconds since the Unix epoch, and the latest
/// release it found, as `x.y.z`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedCheck {
    pub checked_at: u64,
    pub latest: String,
}

/// Remembers the last automatic update lookup for the current user.
pub trait UpdateCheckCache {
    /// The last lookup; none when none is stored or it cannot be read.
    fn read(&self) -> Option<CachedCheck>;
    /// Stores `check`; a failure to store it is ignored.
    fn write(&self, check: &CachedCheck);
}

pub const MINIMUM_JDK: u32 = 8;
pub const MAXIMUM_JDK: u32 = 25;
const MINIMUM_NODE: u32 = 22;
const MINIMUM_PYTHON_MINOR: u32 = 11;
const MAXIMUM_PYTHON_MINOR: u32 = 14;
const MINIMUM_XCODE: u32 = 26;

/// Why Ward may not work on `jdk`, when it is outside the supported range.
pub fn java_warning(jdk: u32) -> Option<String> {
    if jdk > MAXIMUM_JDK {
        return Some(format!("Ward has not been tested on JDK {jdk} and does not support it; it is configured as JDK 25."));
    }
    (jdk < MINIMUM_JDK).then(|| format!("Ward supports Java 8 to 25; the project builds on JDK {jdk}, and Ward may not work with it."))
}

/// Why Ward may not work on the project's Node major; Bun runs JavaScript itself.
pub fn node_warning(project: &Project) -> Option<String> {
    if project.build_tool == BuildTool::Bun || !matches("^\\d{1,9}$", &project.language_version) {
        return None;
    }
    let major: u32 = project.language_version.parse().ok()?;
    (major < MINIMUM_NODE).then(|| format!("Ward supports Node 22 and 24; the project uses Node {major}, and Ward may not work with it."))
}

/// Why the project's Python version is below the oldest Ward supports.
pub fn python_incompatibility(project: &Project) -> Option<String> {
    let (major, minor) = major_minor("^(\\d{1,9})\\.(\\d{1,9})$", &project.language_version)?;
    let below = major < 3 || (major == 3 && minor < MINIMUM_PYTHON_MINOR);
    below.then(|| format!("Python {} is INCOMPATIBLE; Ward supports Python 3.{MINIMUM_PYTHON_MINOR} to 3.{MAXIMUM_PYTHON_MINOR}.", project.language_version))
}

/// Why an Xcode `version` is too old for Ward.
pub fn xcode_incompatibility(version: &str) -> Option<String> {
    let (major, _) = major_minor("^(\\d{1,9})\\.(\\d{1,9})", version)?;
    (major < MINIMUM_XCODE).then(|| format!("Xcode {version} is INCOMPATIBLE; Ward needs Xcode {MINIMUM_XCODE}.0 or newer."))
}

/// The Java feature release of a version string such as `1.8.0_402` or `21.0.2`.
pub fn java_feature(version: &str) -> Option<u32> {
    let normalized = version.strip_prefix("1.").unwrap_or(version);
    let digits: String = normalized.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|regex| regex.is_match(text))
}

fn major_minor(pattern: &str, text: &str) -> Option<(u32, u32)> {
    let captures = Regex::new(pattern).ok()?.captures(text)?;
    Some((captures.get(1)?.as_str().parse().ok()?, captures.get(2)?.as_str().parse().ok()?))
}

/// What an Android Gradle Plugin version needs: the JDK per plugin major and the Gradle minimum of
/// the minors the plugin's release notes name.
pub mod android {
    const GRADLE_MINIMUM: [(&str, &str); 6] = [("8.3", "8.4"), ("8.4", "8.6"), ("8.9", "8.11.1"), ("8.10", "8.11.1"), ("8.11", "8.13"), ("8.12", "8.13")];

    pub fn minimum_jdk(plugin: &str) -> Option<u32> {
        match part(&parts(plugin), 0) {
            major if major >= 8 => Some(17),
            7 => Some(11),
            _ => None,
        }
    }

    pub fn minimum_gradle(plugin: &str) -> Option<&'static str> {
        let parts = parts(plugin);
        if parts.len() < 2 {
            return None;
        }
        let minor = format!("{}.{}", parts[0], parts[1]);
        GRADLE_MINIMUM.iter().find(|(key, _)| *key == minor).map(|(_, gradle)| *gradle)
    }

    /// Whether `version` is older than `minimum`, comparing numeric parts.
    pub fn older(version: &str, minimum: &str) -> bool {
        let (have, need) = (parts(version), parts(minimum));
        (0..have.len().max(need.len())).map(|index| part(&have, index).cmp(&part(&need, index))).find(|order| order.is_ne()).is_some_and(std::cmp::Ordering::is_lt)
    }

    fn parts(version: &str) -> Vec<&str> {
        version.split('.').collect()
    }

    /// The leading digits of the part at `index`; a missing or non-numeric part is zero.
    fn part(parts: &[&str], index: usize) -> u64 {
        parts.get(index).map_or(0, |part| part.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{Framework, Language};
    use std::path::PathBuf;

    fn project(tool: BuildTool, version: &str) -> Project {
        Project { language_version: version.to_owned(), ..Project::new(PathBuf::from("/p"), Language::Python, tool, Framework::None) }
    }

    #[test]
    fn says_when_a_version_is_outside_the_supported_range() {
        assert_eq!(java_warning(17), None);
        assert!(java_warning(26).unwrap().starts_with("Ward has not been tested on JDK 26"));
        assert!(java_warning(7).unwrap().contains("builds on JDK 7"));
        assert_eq!(java_feature("1.8.0_402"), Some(8));
        assert_eq!(java_feature("21.0.2"), Some(21));
        assert!(node_warning(&project(BuildTool::Npm, "20")).unwrap().contains("uses Node 20"));
        assert_eq!(node_warning(&project(BuildTool::Bun, "20")), None);
        assert_eq!(node_warning(&project(BuildTool::Npm, "22")), None);
        assert_eq!(python_incompatibility(&project(BuildTool::Uv, "3.10")).unwrap(), "Python 3.10 is INCOMPATIBLE; Ward supports Python 3.11 to 3.14.");
        assert_eq!(python_incompatibility(&project(BuildTool::Uv, "3.12")), None);
        assert_eq!(xcode_incompatibility("16.4").unwrap(), "Xcode 16.4 is INCOMPATIBLE; Ward needs Xcode 26.0 or newer.");
        assert_eq!(xcode_incompatibility("26.1"), None);
    }

    #[test]
    fn knows_what_the_android_gradle_plugin_needs() {
        assert_eq!((android::minimum_jdk("8.5.0"), android::minimum_jdk("7.4.2"), android::minimum_jdk("4.2")), (Some(17), Some(11), None));
        assert_eq!(android::minimum_gradle("8.9.1"), Some("8.11.1"));
        assert!(android::older("8.10", "8.11.1") && !android::older("8.13", "8.11.1") && !android::older("8.11.1", "8.11.1"));
    }
}
