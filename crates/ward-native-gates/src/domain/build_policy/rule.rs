//! The build policy rules, the options each accepts and the finding they report.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildRule {
    PluginVersionPinned,
    NoDynamicVersion,
    MinimumBuildToolVersion,
    DuplicateDependencyDeclaration,
    DependencyConvergence,
    RequireUpperBound,
    CargoCommonMetadata,
    MultipleCrateVersions,
    NegativeFeatureNames,
    RedundantFeatureNames,
    WildcardDependencies,
}

pub const PREFIX: &str = "ward:build/";

impl BuildRule {
    pub const ALL: [BuildRule; 11] = [
        BuildRule::PluginVersionPinned,
        BuildRule::NoDynamicVersion,
        BuildRule::MinimumBuildToolVersion,
        BuildRule::DuplicateDependencyDeclaration,
        BuildRule::DependencyConvergence,
        BuildRule::RequireUpperBound,
        BuildRule::CargoCommonMetadata,
        BuildRule::MultipleCrateVersions,
        BuildRule::NegativeFeatureNames,
        BuildRule::RedundantFeatureNames,
        BuildRule::WildcardDependencies,
    ];

    pub fn rule_name(self) -> &'static str {
        match self {
            BuildRule::PluginVersionPinned => "plugin-version-pinned",
            BuildRule::NoDynamicVersion => "no-dynamic-version",
            BuildRule::MinimumBuildToolVersion => "minimum-build-tool-version",
            BuildRule::DuplicateDependencyDeclaration => "duplicate-dependency-declaration",
            BuildRule::DependencyConvergence => "dependency-convergence",
            BuildRule::RequireUpperBound => "require-upper-bound",
            BuildRule::CargoCommonMetadata => "cargo-common-metadata",
            BuildRule::MultipleCrateVersions => "multiple-crate-versions",
            BuildRule::NegativeFeatureNames => "negative-feature-names",
            BuildRule::RedundantFeatureNames => "redundant-feature-names",
            BuildRule::WildcardDependencies => "wildcard-dependencies",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            BuildRule::PluginVersionPinned => "Every build plugin names a version.",
            BuildRule::NoDynamicVersion => "No dependency or plugin uses a dynamic version range.",
            BuildRule::MinimumBuildToolVersion => "The build tool is at least the minimum version.",
            BuildRule::DuplicateDependencyDeclaration => "No dependency is declared twice in one build file.",
            BuildRule::DependencyConvergence => "Every dependency resolves to one version across the dependency tree.",
            BuildRule::RequireUpperBound => "No transitive dependency asks for a higher version than the one resolved.",
            BuildRule::CargoCommonMetadata => "A publishable Cargo crate sets its description, license, repository, keywords and categories.",
            BuildRule::MultipleCrateVersions => "Cargo.lock holds one version of each crate.",
            BuildRule::NegativeFeatureNames => "No Cargo feature is named with a negative prefix such as no- or not-.",
            BuildRule::RedundantFeatureNames => "No Cargo feature is named with a redundant prefix or suffix such as use-, with- or -support.",
            BuildRule::WildcardDependencies => "No Cargo dependency from a registry accepts any version (*).",
        }
    }

    pub fn id(self) -> String {
        format!("{PREFIX}{}", self.rule_name())
    }

    /// Whether the rule reads the dependency inventory, which only Maven fills with the versions requested before mediation.
    pub fn inventory(self) -> bool {
        matches!(self, BuildRule::DependencyConvergence | BuildRule::RequireUpperBound)
    }

    /// Whether the `strict` preset enables it (the two inventory rules and the five Cargo-only rules are opt-in).
    pub fn strict(self) -> bool {
        !self.inventory()
            && !matches!(
                self,
                BuildRule::CargoCommonMetadata | BuildRule::MultipleCrateVersions | BuildRule::NegativeFeatureNames | BuildRule::RedundantFeatureNames | BuildRule::WildcardDependencies
            )
    }

    pub fn options(self) -> &'static [&'static str] {
        match self {
            BuildRule::MinimumBuildToolVersion => &["maven", "gradle", "npm", "pnpm", "yarn", "bun", "uv"],
            _ => &[],
        }
    }

    pub fn by_name(name: &str) -> Option<BuildRule> {
        BuildRule::ALL.into_iter().find(|rule| rule.rule_name() == name)
    }

    pub fn by_id(id: &str) -> Option<BuildRule> {
        id.strip_prefix(PREFIX).and_then(BuildRule::by_name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPolicyFinding {
    pub rule: BuildRule,
    pub message: String,
    pub file: String,
    pub line: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_names_round_trip_for_every_rule() {
        for rule in BuildRule::ALL {
            assert_eq!(BuildRule::by_name(rule.rule_name()), Some(rule));
            assert_eq!(BuildRule::by_id(&rule.id()), Some(rule));
            assert!(!rule.description().is_empty());
        }
        assert_eq!(BuildRule::by_id("ward:java/x"), None);
        assert_eq!(BuildRule::by_name("x"), None);
        assert_eq!(BuildRule::PluginVersionPinned.id(), "ward:build/plugin-version-pinned");
    }

    #[test]
    fn only_the_inventory_and_cargo_rules_are_outside_strict_and_only_the_minimum_takes_options() {
        let outside: Vec<&str> = BuildRule::ALL.into_iter().filter(|rule| !rule.strict()).map(BuildRule::rule_name).collect();
        assert_eq!(
            outside,
            [
                "dependency-convergence",
                "require-upper-bound",
                "cargo-common-metadata",
                "multiple-crate-versions",
                "negative-feature-names",
                "redundant-feature-names",
                "wildcard-dependencies"
            ]
        );
        assert_eq!(BuildRule::MinimumBuildToolVersion.options().len(), 7);
        assert!(BuildRule::NoDynamicVersion.options().is_empty());
    }
}
