//! `ward doctor`: whether a project and its environment are ready for Ward.

mod notice;
mod toolchains;

pub use notice::{UpdateHost, UpdateNotice};

use crate::application::agent::AgentIntegration;
use crate::application::rules::RulesService;
use crate::domain::agent::HealthStatus;
use crate::domain::command_type;
use crate::domain::config::{ConfigurationReader, WardConfiguration, WardError};
use crate::domain::doctor::{EnvironmentFacts, EnvironmentInspection, Finding, Installation, InstallationInspection, PinnedTools, ReleaseLookup, RuntimeJdk, XcodeInspection};
use crate::domain::project::{Project, ProjectInspection};
use regex::Regex;
use std::path::Path;
use std::rc::Rc;

const CONFIGURATION: &str = "configuration";
const PRESENT: &str = "configurationPresent";
const ANALYSIS: &str = "ward";

/// What the toolchain findings read beyond the environment facts.
pub struct ToolchainPorts {
    pub runtime_jdk: Box<dyn RuntimeJdk>,
    pub xcode: Box<dyn XcodeInspection>,
    pub pins: Box<dyn PinnedTools>,
}

pub struct DoctorService {
    detector: Rc<dyn ProjectInspection>,
    environment: Box<dyn EnvironmentInspection>,
    configurations: Box<dyn ConfigurationReader>,
    integrations: Rc<[Box<dyn AgentIntegration>]>,
    toolchains: ToolchainPorts,
}

impl DoctorService {
    pub fn new(detector: Rc<dyn ProjectInspection>, environment: Box<dyn EnvironmentInspection>, configurations: Box<dyn ConfigurationReader>, integrations: Rc<[Box<dyn AgentIntegration>]>, toolchains: ToolchainPorts) -> DoctorService {
        DoctorService { detector, environment, configurations, integrations, toolchains }
    }

    /// The findings for the project that contains `start`; `rules` checks the rule files.
    pub fn diagnose(&self, start: &Path, rules: &RulesService) -> Vec<Finding> {
        let Some(project) = self.detector.detect(start) else {
            return vec![Finding::error("project", "No supported project detected.")];
        };
        let root = project.root.clone();
        let facts = self.environment.inspect(&root);
        log::debug!("event=doctor-inspection executables={}", facts.executables.len());
        let mut findings = vec![Finding::ok("project", &root.to_string_lossy())];
        let present = facts.flag(PRESENT);
        let read = present.then(|| self.configurations.read(&root.join("ward.toml")));
        // The gate types ward.toml enables, or none when it cannot be read.
        let gates: Vec<String> = match &read {
            Some(Ok(configuration)) => configuration.checks.iter().filter(|check| check.enabled).map(|check| check.gate_type.clone()).collect(),
            _ => Vec::new(),
        };
        findings.extend(toolchains::findings(&project, &facts, &self.toolchains, &gates));
        findings.push(if present { Finding::ok(CONFIGURATION, "Configuration is present.") } else { Finding::error(CONFIGURATION, "Run 'ward init'.") });
        findings.push(self.integration(&project, &facts));
        if let Some(folder) = self.environment.missing_hooks_path(&root) {
            findings.push(Finding::warning("git-hooks", &format!("Git runs no hook: core.hooksPath points to '{folder}', which does not exist. Create the folder, or run 'ward init --shared-hooks' to write the hooks there.")));
        }
        if let Some(read) = &read {
            findings.extend(configuration_findings(read, &root, rules));
        }
        findings
    }

    fn integration(&self, project: &Project, facts: &EnvironmentFacts) -> Finding {
        let configured: Vec<(&dyn AgentIntegration, HealthStatus)> = self
            .integrations
            .iter()
            .map(|adapter| {
                let shared = adapter.installs_at_repository_root();
                (adapter.as_ref(), adapter.health(project.install_root(shared), &project.install_path(shared)).status)
            })
            .filter(|(_, status)| *status != HealthStatus::Missing)
            .collect();
        if configured.is_empty() {
            return if facts.flag("openCodeCommandPresent") { Finding::ok("integration", "OpenCode integration present.") } else { Finding::warning("integration", "No supported agent integration configured.") };
        }
        let mut entries: Vec<String> = configured
            .iter()
            .map(|(adapter, status)| {
                let mut capabilities: Vec<&str> = adapter.capabilities().iter().map(|capability| capability.name()).collect();
                capabilities.sort_unstable();
                format!("{}={} [[{}]]", adapter.id(), health_name(*status), capabilities.join(", "))
            })
            .collect();
        entries.sort();
        let healthy = configured.iter().all(|(_, status)| *status == HealthStatus::Installed);
        let summary = format!("Configured integrations: {}{}", entries.join(", "), if healthy { "." } else { "; re-run integrate to repair." });
        if healthy { Finding::ok("integration", &summary) } else { Finding::warning("integration", &summary) }
    }
}

fn health_name(status: HealthStatus) -> &'static str {
    match status {
        HealthStatus::Installed => "installed",
        HealthStatus::Missing => "missing",
        HealthStatus::Partial => "partial",
        HealthStatus::Conflict => "conflict",
    }
}

/// An unreadable `ward.toml`, then the type of each check, then the rule file of each `ward` check.
fn configuration_findings(read: &Result<WardConfiguration, WardError>, root: &Path, rules: &RulesService) -> Vec<Finding> {
    let Ok(configuration) = read else {
        return vec![Finding::error(CONFIGURATION, "Configuration could not be read. Fix ward.toml and run doctor again.")];
    };
    let mut findings: Vec<Finding> = configuration.checks.iter().map(|check| {
        let message = if check.gate_type == command_type::COMMAND { "type command (not a recognized tool; set uses to attach a built-in type)".to_owned() } else { format!("type {}", check.gate_type) };
        Finding::ok(&format!("check {}", check.name), &message)
    }).collect();
    for check in configuration.checks.iter().filter(|check| check.enabled && check.gate_type == ANALYSIS) {
        match rules.configuration_of(root, &check.name, check.analysis.rules_file.as_deref(), !check.analysis.rules.is_empty()) {
            Some(Ok(count)) => findings.push(Finding::ok("rule configuration", &format!("{count} rule(s) selected and valid."))),
            Some(Err(problems)) => findings.extend(problems.iter().map(|problem| Finding::error("rule configuration", problem))),
            None => {}
        }
    }
    findings
}

/// Whether a newer Ward release exists; never a reason for doctor to fail.
pub struct UpdateCheck {
    running: String,
    lookup: Box<dyn ReleaseLookup>,
    opted_out: bool,
    installation: Box<dyn InstallationInspection>,
}

pub const OPT_OUT: &str = "WARD_NO_UPDATE_CHECK";
const INSTALL: &str = "curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh";
const INSTALL_WINDOWS: &str = "irm https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.ps1 | iex";
const BREW_UPGRADE: &str = "brew update && brew upgrade ward-ai-hq/tap/ward";
const SCOOP_UPDATE: &str = "scoop update ward";
const DOWNLOADS: &str = "https://github.com/RicardoRB/ward-ai/releases/download";

impl UpdateCheck {
    pub fn new(running: &str, lookup: Box<dyn ReleaseLookup>, opted_out: bool, installation: Box<dyn InstallationInspection>) -> UpdateCheck {
        UpdateCheck { running: running.to_owned(), lookup, opted_out, installation }
    }

    /// The `ward` finding: an outdated or unknown version is a warning.
    pub fn finding(&self) -> Finding {
        if self.opted_out {
            return Finding::ok("ward", &format!("Update check disabled by {OPT_OUT}."));
        }
        let Some(running) = release(&self.running) else {
            return Finding::ok("ward", &format!("Development build {}.", self.running));
        };
        match self.lookup.latest().as_deref().and_then(release) {
            None => Finding::warning("ward", &format!("Could not determine the latest release (you have v{}).", shown(running))),
            Some(latest) if latest > running => Finding::warning("ward", &outdated(latest, running, self.installation.installation())),
            Some(_) => Finding::ok("ward", &format!("v{} is the latest release.", shown(running))),
        }
    }
}

fn shown(version: [u32; 3]) -> String {
    format!("{}.{}.{}", version[0], version[1], version[2])
}

/// The line that names the newer release and how to install it.
fn outdated(latest: [u32; 3], running: [u32; 3], installation: Installation) -> String {
    let latest = shown(latest);
    format!("v{latest} is available (you have v{}). Update: {}", shown(running), update_command(installation, &latest))
}

/// The command that installs release `latest` the way the running binary was installed.
fn update_command(installation: Installation, latest: &str) -> String {
    match installation {
        Installation::UnixScript => INSTALL.to_owned(),
        Installation::WindowsScript => INSTALL_WINDOWS.to_owned(),
        Installation::Homebrew => BREW_UPGRADE.to_owned(),
        Installation::Scoop => SCOOP_UPDATE.to_owned(),
        Installation::Deb(architecture) => deb_command(&format!("{DOWNLOADS}/v{latest}"), &format!("ward-linux-{architecture}.deb")),
        Installation::Rpm(architecture) => format!("sudo dnf install {DOWNLOADS}/v{latest}/ward-linux-{architecture}.rpm"),
    }
}

/// `apt` installs no package from an address, so the package is downloaded into a folder of its own.
fn deb_command(release: &str, package: &str) -> String {
    format!("(cd \"$(mktemp -d)\" && curl -fsSLO {release}/{package} && sudo apt install ./{package})")
}

/// The capture groups of the version pattern of `release`.
const MAJOR_GROUP: usize = 1;
const MINOR_GROUP: usize = 2;
const PATCH_GROUP: usize = 3;

/// A release version `x.y.z`, with an optional `v`; none for a development build.
pub fn release(text: &str) -> Option<[u32; 3]> {
    let captures = Regex::new("^v?(\\d{1,9})\\.(\\d{1,9})\\.(\\d{1,9})$").ok()?.captures(text.trim())?;
    let part = |index: usize| captures.get(index).and_then(|group| group.as_str().parse().ok());
    Some([part(MAJOR_GROUP)?, part(MINOR_GROUP)?, part(PATCH_GROUP)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Latest(Option<&'static str>);

    impl ReleaseLookup for Latest {
        fn latest(&self) -> Option<String> {
            self.0.map(str::to_owned)
        }
    }

    struct Installed(Installation);

    impl InstallationInspection for Installed {
        fn installation(&self) -> Installation {
            self.0
        }
    }

    /// Counts how often the installation is asked for.
    struct Counted(Rc<Cell<u32>>);

    impl InstallationInspection for Counted {
        fn installation(&self) -> Installation {
            self.0.set(self.0.get() + 1);
            Installation::UnixScript
        }
    }

    fn check(running: &str, latest: Option<&'static str>) -> Finding {
        UpdateCheck::new(running, Box::new(Latest(latest)), false, Box::new(Installed(Installation::UnixScript))).finding()
    }

    fn outdated_check(installation: Installation) -> String {
        UpdateCheck::new("0.12.4", Box::new(Latest(Some("v0.12.10"))), false, Box::new(Installed(installation))).finding().message
    }

    #[test]
    fn reports_the_release_state_as_the_jar() {
        assert_eq!(check("0.13.0-SNAPSHOT", None), Finding::ok("ward", "Development build 0.13.0-SNAPSHOT."));
        assert_eq!(check("0.12.4", Some("v0.12.4")), Finding::ok("ward", "v0.12.4 is the latest release."));
        assert_eq!(check("0.12.4", None), Finding::warning("ward", "Could not determine the latest release (you have v0.12.4)."));
        assert_eq!(UpdateCheck::new("0.12.4", Box::new(Latest(None)), true, Box::new(Installed(Installation::UnixScript))).finding().message, "Update check disabled by WARD_NO_UPDATE_CHECK.");
        assert_eq!(release("0.12"), None);
    }

    #[test]
    fn the_installation_is_asked_for_only_when_a_newer_release_is_shown() {
        let asked = Rc::new(Cell::new(0));
        for (latest, expected) in [(None, 0), (Some("v0.12.4"), 0), (Some("v0.12.10"), 1)] {
            UpdateCheck::new("0.12.4", Box::new(Latest(latest)), false, Box::new(Counted(Rc::clone(&asked)))).finding();
            assert_eq!(asked.get(), expected, "{latest:?}");
        }
    }

    #[test]
    fn an_outdated_release_names_the_command_of_the_installation() {
        let commands = [
            (Installation::UnixScript, "curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh"),
            (Installation::WindowsScript, "irm https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.ps1 | iex"),
            (Installation::Homebrew, "brew update && brew upgrade ward-ai-hq/tap/ward"),
            (Installation::Scoop, "scoop update ward"),
            (Installation::Deb("x86_64"), "(cd \"$(mktemp -d)\" && curl -fsSLO https://github.com/RicardoRB/ward-ai/releases/download/v0.12.10/ward-linux-x86_64.deb && sudo apt install ./ward-linux-x86_64.deb)"),
            (Installation::Rpm("aarch64"), "sudo dnf install https://github.com/RicardoRB/ward-ai/releases/download/v0.12.10/ward-linux-aarch64.rpm"),
        ];
        for (installation, command) in commands {
            assert_eq!(outdated_check(installation), format!("v0.12.10 is available (you have v0.12.4). Update: {command}"), "{installation:?}");
        }
    }
}
