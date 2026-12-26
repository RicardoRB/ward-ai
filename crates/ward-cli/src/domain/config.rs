//! The parsed `ward.toml`: checks in declaration order, and how profiles and names select them.

use std::fmt;
use ward_native_gates::domain::api_compat::ApiCompatOptions;

pub const FILE_NAME: &str = "ward.toml";
pub const DEFAULT_PROFILE: &str = "default";
pub const DEFAULT_MAX_FINDINGS: usize = 50;
pub const SUPPORTED_VERSION: i64 = 2;
/// The profile of the agent hooks, which narrows checks to the edited paths.
pub const EDIT_PROFILE: &str = "edit";

/// A failure Ward explains in one line: the CLI prints `ward: <message>` and exits 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardError(pub String);

impl fmt::Display for WardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WardError {}

impl WardError {
    pub fn new(message: impl Into<String>) -> WardError {
        WardError(message.into())
    }
}

/// Reads `ward.toml`.
pub trait ConfigurationReader {
    fn read(&self, file: &std::path::Path) -> Result<WardConfiguration, WardError>;
}

/// How a per-edit check narrows one check: the `[checks.<name>.paths]` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialGateConfiguration {
    pub matches: Vec<String>,
    pub full: Vec<String>,
    pub args: Vec<String>,
    pub item: String,
    pub separator: Option<String>,
    pub command: Vec<String>,
}

/// One layer boundary: the layers (`from`) and the layers they must not reach (`forbidden`).
pub type LayerBoundary = (Vec<String>, Vec<String>);

/// The lowest severity of a finding that fails a `ward` check (`fail-on`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FailOn {
    /// Only error findings fail the check; warnings are reported.
    #[default]
    Error,
    /// Warning findings fail the check too.
    Warning,
}

/// The size the analysis cache is pruned to at the end of a run, in MiB.
pub const DEFAULT_CACHE_MAX_SIZE_MIB: u64 = 2048;

/// The `[cache]` table of `ward.toml`, read once for the whole run: every check, member projects
/// included, uses the folder of the file the run started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheSettings {
    /// The folder of the `ward.toml` that was read; relative cache folders start here.
    /// Empty when no file was read: they then start at the root of the analysed project.
    pub base: std::path::PathBuf,
    /// `directory`: the cache folder, absolute or relative to `base`; none keeps `.ward/cache`.
    pub directory: Option<String>,
    /// `max-size-mib`: the size the analysis cache is pruned to; 0 keeps every entry.
    pub max_size_mib: u64,
}

impl Default for CacheSettings {
    fn default() -> Self {
        Self { base: std::path::PathBuf::new(), directory: None, max_size_mib: DEFAULT_CACHE_MAX_SIZE_MIB }
    }
}

/// The keys of a `ward` check that choose its rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnalysisSettings {
    /// `rules`: the ids this check runs; empty selects through `ward-rules.toml`.
    pub rules: Vec<String>,
    /// `rules-file`: the project-relative path of the rule configuration file.
    pub rules_file: Option<String>,
    /// `architecture-file`: the project-relative path of the general architecture rules; none
    /// reads `ward-architecture.toml` when it exists.
    pub architecture_file: Option<String>,
    /// `java-classpath`: the project-relative file that lists the classpath entries.
    pub java_classpath: Option<String>,
    /// Keys that are set but that the Rust build cannot honour yet.
    pub unsupported: Vec<String>,
    /// `[[layers]]`: per boundary, the layers (`from`) that must not reach the `forbidden` ones.
    pub layers: Vec<LayerBoundary>,
    /// `cycles.roots`: the directories whose subfolders must not form a cycle.
    pub cycle_roots: Vec<String>,
    /// `[[independence]]`: per table, the modules that must not depend on each other.
    pub independence: Vec<Vec<String>>,
    /// Not a key: the project-relative files this run names (`--path`, or edited by an agent),
    /// which the gate analyses even when they look minified.
    pub named: Vec<String>,
    /// Not a key: `--scope production` leaves the findings in test files out of the gate.
    pub production_only: bool,
    /// `honor-suppressions`: findings that a reviewed `eslint-disable-next-line <rule>` or
    /// `eslint-disable-line <rule>` comment of the project suppresses are listed apart and do not
    /// fail the gate. Defaults to true when the key is absent.
    pub honor_suppressions: bool,
    /// `fail-on`: the lowest severity of a confident finding that fails the gate.
    pub fail_on: FailOn,
    /// Not a key of the check: the top-level `[cache]` table.
    pub cache: CacheSettings,
}

/// The `report`, `minimum-branches` and `max` keys of a `coverage` or `crap` check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverageSettings {
    /// Project-relative report paths or globs; empty means the conventional report.
    pub reports: Vec<String>,
    pub minimum_branches: Option<u32>,
    /// The CRAP score above which a function is a finding.
    pub crap_max: Option<u32>,
}

/// The policy of a `license` check: a deny or an allow list of SPDX identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseOptions {
    /// `allow = [...]` was set: only the listed licenses pass.
    pub allow: bool,
    pub patterns: Vec<String>,
    pub exceptions: Vec<String>,
    /// Lower-case scope names; empty checks every scope.
    pub scopes: Vec<String>,
    /// `unknown = "fail"` (the default) or `"warn"`.
    pub unknown_fails: bool,
}

impl Default for LicenseOptions {
    fn default() -> LicenseOptions {
        LicenseOptions {
            allow: false,
            patterns: vec!["GPL-*".to_owned(), "AGPL-*".to_owned()],
            exceptions: vec!["Classpath-exception-2.0".to_owned()],
            scopes: Vec::new(),
            unknown_fails: true,
        }
    }
}

/// How the `vulnerabilities` check gets the packages of a Maven or Gradle project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolve {
    /// The build tool resolves the graph, which runs the build scripts of the project (the default).
    BuildTool,
    /// Only lockfiles are read and no build tool is started.
    LockfileOnly,
}

/// `minimum-severity`, `max-age-days`, `resolve` and `honor-suppressions` of a `vulnerabilities` check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VulnerabilityOptions {
    pub minimum_severity: String,
    pub max_age_days: u32,
    pub resolve: Resolve,
    /// `honor-suppressions`: the `[[IgnoredVulns]]` of the project's `osv-scanner.toml` do not fail
    /// the gate and are listed apart. On by default.
    pub honor_suppressions: bool,
}

/// How many days old an advisory database may be before the vulnerability gate refreshes it.
const DEFAULT_VULNERABILITY_MAX_AGE_DAYS: u32 = 7;

impl Default for VulnerabilityOptions {
    fn default() -> VulnerabilityOptions {
        VulnerabilityOptions { minimum_severity: "low".to_owned(), max_age_days: DEFAULT_VULNERABILITY_MAX_AGE_DAYS, resolve: Resolve::BuildTool, honor_suppressions: true }
    }
}

/// `minimum-age-days` and `internal` of a `dependency-trust` check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustSettings {
    /// How many days old a resolved version must be; 0 turns the age rule off.
    pub minimum_age_days: u32,
    /// Package names no public registry holds: an exact name, or a prefix that ends in `*`.
    pub internal: Vec<String>,
}

/// How many days old a resolved version must be when a `dependency-trust` check does not say.
const DEFAULT_TRUST_MINIMUM_AGE_DAYS: u32 = 2;

impl Default for TrustSettings {
    fn default() -> TrustSettings {
        TrustSettings { minimum_age_days: DEFAULT_TRUST_MINIMUM_AGE_DAYS, internal: Vec::new() }
    }
}

/// The keys of the checks that read the dependency inventory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencySettings {
    pub license: LicenseOptions,
    pub vulnerabilities: VulnerabilityOptions,
    pub trust: TrustSettings,
}

/// The options of a `secrets` check besides `exclude-paths`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecretsSettings {
    /// Also scan the lines every commit added.
    pub scan_history: bool,
    /// The first day of the history to scan, as an ISO date; all of it when unset.
    pub history_since: Option<String>,
    /// `[checks.<name>.prompts] enabled`: the agent hooks scan prompts with this check.
    pub scan_prompts: bool,
}

/// The base ref `openapi-compat` compares against when a check declares none.
pub const DEFAULT_OPENAPI_BASE: &str = "origin/main";

/// The options of an `openapi-*` check: `spec` and `base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApiSettings {
    /// The project-relative OpenAPI file the check reads.
    pub spec: String,
    /// The Git ref `openapi-compat` compares against.
    pub base: String,
    /// The `rules-file` of an `openapi-lint` check, when it names one.
    pub rules_file: Option<String>,
}

/// One `[checks.<name>]` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateConfiguration {
    pub name: String,
    pub gate_type: String,
    pub enabled: bool,
    pub command: Vec<String>,
    pub profiles: Vec<String>,
    pub partial: Option<PartialGateConfiguration>,
    /// The `minimum` of a mutation or coverage check, when set.
    pub minimum: Option<i64>,
    /// The `minimums` table of a `cargo-mutants` check: the score each named package must reach on its own.
    pub package_minimums: std::collections::BTreeMap<String, i64>,
    pub analysis: AnalysisSettings,
    /// `exclude-paths` of a `secrets` check: globs of root-relative paths it does not scan.
    pub exclude_paths: Vec<String>,
    pub secrets: SecretsSettings,
    pub coverage: CoverageSettings,
    pub dependencies: DependencySettings,
    /// `spec` and `base` of an `openapi-*` check; none for other checks and for a disabled one without `spec`.
    pub openapi: Option<OpenApiSettings>,
    /// `base`, `include` and `modules` of an `api-compat` check.
    pub api_compat: ApiCompatOptions,
    /// The `platform` of an `xcodebuild-test` check: `iOS Simulator` or `macOS`.
    pub platform: Option<String>,
    /// The `directory` of a `tsc`, `vitest`, `stryker` or `coverage` check: a project-relative `/` path of the package it runs in.
    pub directory: Option<String>,
}

impl GateConfiguration {
    /// A check in the `default` profile whose type is its name, as the Java tests build one.
    pub fn simple(name: &str, enabled: bool, command: &[&str]) -> GateConfiguration {
        GateConfiguration {
            name: name.to_owned(),
            gate_type: name.to_owned(),
            enabled,
            command: command.iter().map(|part| (*part).to_owned()).collect(),
            profiles: vec![DEFAULT_PROFILE.to_owned()],
            partial: None,
            minimum: None,
            package_minimums: std::collections::BTreeMap::new(),
            analysis: AnalysisSettings::default(),
            exclude_paths: Vec::new(),
            secrets: SecretsSettings::default(),
            coverage: CoverageSettings::default(),
            dependencies: DependencySettings::default(),
            openapi: None,
            api_compat: ApiCompatOptions::default(),
            platform: None,
            directory: None,
        }
    }

    fn belongs_to(&self, profiles: &[String]) -> bool {
        self.profiles.iter().any(|own| profiles.contains(own))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WardConfiguration {
    pub checks: Vec<GateConfiguration>,
    pub max_findings: usize,
    /// The top-level `[cache]` table.
    pub cache: CacheSettings,
}

impl WardConfiguration {
    /// Every profile any check belongs to, in first-seen order.
    pub fn profile_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for profile in self.checks.iter().flat_map(|check| &check.profiles) {
            if !names.contains(profile) {
                names.push(profile.clone());
            }
        }
        names
    }

    pub fn enabled_count(&self) -> usize {
        self.checks.iter().filter(|check| check.enabled).count()
    }

    pub fn has_check(&self, name: &str) -> bool {
        self.checks.iter().any(|check| check.name == name)
    }

    /// The checks of the requested profiles, or of `default` when none is requested.
    pub fn for_profiles(&self, requested: &[String]) -> Result<WardConfiguration, WardError> {
        let names: Vec<String> = if requested.is_empty() {
            vec![DEFAULT_PROFILE.to_owned()]
        } else {
            requested.to_vec()
        };
        if names.iter().any(|name| name.trim().is_empty()) {
            return Err(WardError::new("Profile names must not be blank."));
        }
        self.require_known(&names)?;
        let checks = self.checks.iter().filter(|check| check.belongs_to(&names)).cloned().collect();
        Ok(WardConfiguration { checks, max_findings: self.max_findings, cache: self.cache.clone() })
    }

    /// Only the named checks, enabled, in declaration order.
    pub fn only_names(&self, names: &[String]) -> WardConfiguration {
        let checks = self
            .checks
            .iter()
            .filter(|check| names.contains(&check.name))
            .map(|check| GateConfiguration { enabled: true, ..check.clone() })
            .collect();
        WardConfiguration { checks, max_findings: DEFAULT_MAX_FINDINGS, cache: self.cache.clone() }
    }

    fn require_known(&self, names: &[String]) -> Result<(), WardError> {
        let known = self.profile_names();
        if names.iter().any(|name| name == DEFAULT_PROFILE) && !known.iter().any(|k| k == DEFAULT_PROFILE) {
            return Err(WardError::new(
                "Nothing belongs to the default profile; pass --profile or add default to a gate's profiles.",
            ));
        }
        let mut unknown: Vec<&String> = Vec::new();
        for name in names {
            if !known.contains(name) && !unknown.contains(&name) {
                unknown.push(name);
            }
        }
        if unknown.is_empty() {
            return Ok(());
        }
        Err(WardError::new(format!(
            "Unknown profiles {}. Available profiles: {}",
            list(unknown.iter().map(|name| name.as_str())),
            list(known.iter().map(String::as_str)),
        )))
    }
}

/// A list the way Java prints it: `[a, b]`.
pub fn list<'a>(items: impl Iterator<Item = &'a str>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(name: &str, enabled: bool, profiles: &[&str]) -> GateConfiguration {
        GateConfiguration {
            profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
            ..GateConfiguration::simple(name, enabled, &["true"])
        }
    }

    fn configuration() -> WardConfiguration {
        WardConfiguration {
            checks: vec![
                gate("a", true, &["default", "ci"]),
                gate("b", false, &["ci"]),
                gate("c", true, &["edit"]),
            ],
            max_findings: DEFAULT_MAX_FINDINGS,
            cache: CacheSettings::default(),
        }
    }

    fn names(configuration: &WardConfiguration) -> Vec<&str> {
        configuration.checks.iter().map(|check| check.name.as_str()).collect()
    }

    #[test]
    fn profiles_are_listed_in_first_seen_order() {
        assert_eq!(configuration().profile_names(), ["default", "ci", "edit"]);
        assert_eq!(configuration().enabled_count(), 2);
        assert!(configuration().has_check("b"));
        assert!(!configuration().has_check("z"));
    }

    #[test]
    fn no_profile_selects_the_default_profile() {
        assert_eq!(names(&configuration().for_profiles(&[]).unwrap()), ["a"]);
    }

    #[test]
    fn requested_profiles_select_the_checks_of_any_of_them_including_disabled_ones() {
        let requested = vec!["ci".to_owned(), "edit".to_owned()];
        assert_eq!(names(&configuration().for_profiles(&requested).unwrap()), ["a", "b", "c"]);
    }

    #[test]
    fn an_unknown_profile_is_named_with_the_available_ones() {
        let error = configuration().for_profiles(&["x".into(), "x".into(), "y".into()]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Unknown profiles [x, y]. Available profiles: [default, ci, edit]"
        );
    }

    #[test]
    fn a_blank_profile_name_is_rejected() {
        let error = configuration().for_profiles(&["  ".into()]).unwrap_err();
        assert_eq!(error.to_string(), "Profile names must not be blank.");
    }

    #[test]
    fn the_default_profile_must_exist_when_it_is_asked_for() {
        let only_edit = WardConfiguration {
            checks: vec![gate("c", true, &["edit"])],
            max_findings: DEFAULT_MAX_FINDINGS,
            cache: CacheSettings::default(),
        };
        let error = only_edit.for_profiles(&[]).unwrap_err();
        assert!(error.to_string().starts_with("Nothing belongs to the default profile;"));
    }

    #[test]
    fn named_checks_are_enabled_and_keep_declaration_order() {
        let named = configuration().only_names(&["c".to_owned(), "b".to_owned()]);
        assert_eq!(names(&named), ["b", "c"]);
        assert!(named.checks.iter().all(|check| check.enabled));
    }
}
