//! The gates init offers a .NET project and the presets that select them.

use crate::domain::init::{GateOption, Preset};

const STANDARD: [&str; 3] = ["dotnet-build", "dotnet-test", "coverage"];
const STRICT: [&str; 4] = ["dotnet-build", "dotnet-test", "coverage", "stryker-net"];
const COVERAGE_DIRECTORY: &str = ".ward/reports/dotnet";
pub const REPORT: &str = ".ward/reports/dotnet/*/coverage.cobertura.xml";
const STANDARD_COVERAGE: u32 = 80;
const STRICT_COVERAGE: u32 = 85;
const STRICT_BRANCHES: u32 = 75;
const STRICT_MUTATION: u32 = 60;

/// Whether `dotnet` is on the path, and the preset that sets the thresholds.
pub struct DotnetTools {
    pub preset: Option<Preset>,
    pub available: bool,
}

impl DotnetTools {
    fn strict(&self) -> bool {
        self.preset == Some(Preset::Strict)
    }

    /// `command`, warnings as errors under strict.
    fn with_strict_flags(&self, command: &[&str]) -> Vec<String> {
        let flags: &[&str] = if self.strict() { &["-warnaserror"] } else { &[] };
        command.iter().chain(flags).map(|argument| (*argument).to_owned()).collect()
    }

    fn option(&self, id: &str, command: Vec<String>, settings: Vec<(String, String)>) -> GateOption {
        let availability = if self.available { "dotnet command available." } else { "dotnet is unavailable; install the .NET SDK from https://dotnet.microsoft.com/download before running this gate." };
        GateOption { id: id.to_owned(), command, available: self.available, availability: availability.to_owned(), settings }
    }

    /// The analysis gates, in the order init offers and writes them.
    pub fn gates(&self) -> Vec<GateOption> {
        let mut coverage = vec![("minimum".to_owned(), (if self.strict() { STRICT_COVERAGE } else { STANDARD_COVERAGE }).to_string())];
        if self.strict() {
            coverage.push(("minimum-branches".to_owned(), STRICT_BRANCHES.to_string()));
        }
        coverage.push(("report".to_owned(), REPORT.to_owned()));
        let mutation = if self.strict() { vec![("minimum".to_owned(), STRICT_MUTATION.to_string())] } else { Vec::new() };
        vec![
            self.option("dotnet-build", self.with_strict_flags(&["dotnet", "build"]), Vec::new()),
            self.option("dotnet-test", self.with_strict_flags(&["dotnet", "test", "--collect:XPlat Code Coverage", "--results-directory", COVERAGE_DIRECTORY]), Vec::new()),
            GateOption { id: "coverage".to_owned(), command: Vec::new(), available: true, availability: "Reads the Cobertura report that the dotnet-test gate writes; it runs no command.".to_owned(), settings: coverage },
            self.option("stryker-net", ["dotnet", "stryker", "--reporter", "json", "--output", ".ward/stryker"].map(str::to_owned).to_vec(), mutation),
        ]
    }
}

/// The gates a preset selects for a .NET project.
pub fn preset_gates(preset: Preset) -> Vec<&'static str> {
    if preset == Preset::Strict { STRICT.to_vec() } else { STANDARD.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_treats_warnings_as_errors_and_sets_the_branch_minimum() {
        let strict = DotnetTools { preset: Some(Preset::Strict), available: false }.gates();
        assert_eq!(strict[1].command.last().map(String::as_str), Some("-warnaserror"));
        assert_eq!(strict[2].settings.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["minimum", "minimum-branches", "report"]);
        assert!(strict[2].available && strict[2].command.is_empty());
        assert_eq!(strict[3].settings, [("minimum".to_owned(), "60".to_owned())]);
        let standard = DotnetTools { preset: None, available: true }.gates();
        assert_eq!(standard[0].command, ["dotnet", "build"]);
        assert_eq!(standard[0].availability, "dotnet command available.");
        assert_eq!(preset_gates(Preset::Standard).len(), 3);
    }
}
