//! The gates init offers a Cargo project and the presets that select them.

use crate::domain::init::{GateOption, Preset};

pub const REPORT: &str = ".ward/reports/coverage.lcov";
const WORKSPACE: &str = "--workspace";
const STANDARD: [&str; 3] = ["cargo-clippy", "cargo-test", "coverage"];
const STRICT: [&str; 4] = ["cargo-clippy", "cargo-test", "coverage", "cargo-mutants"];
const STANDARD_COVERAGE: u32 = 80;
const STRICT_COVERAGE: u32 = 85;
const STRICT_MUTATION: u32 = 60;

/// Which executables the gates find on the path.
pub struct RustTools {
    pub preset: Option<Preset>,
    pub cargo: bool,
    pub llvm_cov: bool,
    pub mutants: bool,
}

impl RustTools {
    fn strict(&self) -> bool {
        self.preset == Some(Preset::Strict)
    }

    /// `head`, then `--all-features` under strict, then `tail`.
    fn with_features(&self, head: &[&str], tail: &[&str]) -> Vec<String> {
        let features: &[&str] = if self.strict() { &["--all-features"] } else { &[] };
        head.iter().chain(features).chain(tail).map(|argument| (*argument).to_owned()).collect()
    }

    fn cargo(&self, id: &str, command: Vec<String>) -> GateOption {
        let availability = if self.cargo { "cargo available." } else { "cargo is not on PATH; install Rust with rustup (https://rustup.rs)." };
        GateOption { id: id.to_owned(), command, available: self.cargo, availability: availability.to_owned(), settings: Vec::new() }
    }

    fn installed(id: &str, command: Vec<String>, tool: &str, available: bool, settings: Vec<(String, String)>) -> GateOption {
        let availability = if available { format!("{tool} available.") } else { format!("{tool} is not on PATH; run `cargo install --locked {tool}`.") };
        GateOption { id: id.to_owned(), command, available, availability, settings }
    }

    /// The analysis gates, in the order init offers and writes them.
    pub fn gates(&self) -> Vec<GateOption> {
        let coverage = vec![("report".to_owned(), REPORT.to_owned()), ("minimum".to_owned(), (if self.strict() { STRICT_COVERAGE } else { STANDARD_COVERAGE }).to_string())];
        let mutation = if self.strict() { vec![("minimum".to_owned(), STRICT_MUTATION.to_string())] } else { Vec::new() };
        vec![
            self.cargo("cargo-clippy", self.with_features(&["cargo", "clippy", WORKSPACE, "--all-targets"], &["--", "-D", "warnings"])),
            self.cargo("cargo-test", self.with_features(&["cargo", "test", WORKSPACE], &[])),
            Self::installed("coverage", self.with_features(&["cargo", "llvm-cov", WORKSPACE], &["--lcov", "--output-path", REPORT]), "cargo-llvm-cov", self.llvm_cov, coverage),
            Self::installed("cargo-mutants", ["cargo", "mutants", WORKSPACE].map(str::to_owned).to_vec(), "cargo-mutants", self.mutants, mutation),
        ]
    }
}

/// The gates a preset selects for a Cargo project.
pub fn preset_gates(preset: Preset) -> Vec<&'static str> {
    if preset == Preset::Strict { STRICT.to_vec() } else { STANDARD.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_turns_every_feature_on_and_sets_the_mutation_minimum() {
        let strict = RustTools { preset: Some(Preset::Strict), cargo: false, llvm_cov: true, mutants: false }.gates();
        assert_eq!(strict[0].command.join(" "), "cargo clippy --workspace --all-targets --all-features -- -D warnings");
        assert_eq!(strict[0].availability, "cargo is not on PATH; install Rust with rustup (https://rustup.rs).");
        assert_eq!(strict[2].settings[1], ("minimum".to_owned(), "85".to_owned()));
        assert_eq!(strict[3].availability, "cargo-mutants is not on PATH; run `cargo install --locked cargo-mutants`.");
        let standard = RustTools { preset: None, cargo: true, llvm_cov: true, mutants: true }.gates();
        assert_eq!(standard[2].command.join(" "), "cargo llvm-cov --workspace --lcov --output-path .ward/reports/coverage.lcov");
        assert!(standard[3].settings.is_empty());
        assert_eq!(preset_gates(Preset::Strict).len(), 4);
    }
}
