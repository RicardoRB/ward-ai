//! The named sets of rules that `ward-rules.toml` selects.
use super::RuleDefinition;
use std::collections::BTreeSet;

/// A named set of rules. `Strict` selects the rules of `Standard` too, `None` selects nothing, and
/// `Agent` is listed by no row: it follows the category of the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RulePreset {
    /// Selects no rule.
    None,
    /// The standard rules.
    Standard,
    /// The standard rules and the stricter ones.
    Strict,
    /// Strict for defects, standard for taste.
    Agent,
}

/// The categories in which `Agent` selects as `Strict`: defects, not taste.
const AGENT_STRICT: [&str; 6] = [
    "security",
    "secrets",
    "correctness",
    "null-safety",
    "error-handling",
    "concurrency",
];

impl RulePreset {
    const ALL: [Self; 4] = [Self::None, Self::Standard, Self::Strict, Self::Agent];

    /// Every preset, in the order `ward-rules.toml` errors list them.
    #[must_use]
    pub const fn all() -> [Self; 4] {
        Self::ALL
    }

    /// The preset named `key` in lower case.
    #[must_use]
    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.key() == key)
    }

    /// The name used in rule rows and in `ward-rules.toml`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Standard => "standard",
            Self::Strict => "strict",
            Self::Agent => "agent",
        }
    }

    /// Whether this preset selects `rule`, from its presets and its category.
    #[must_use]
    pub fn selects(self, rule: &RuleDefinition) -> bool {
        self.selects_listed(rule.presets(), rule.category())
    }

    /// Whether a rule of `category` that lists `listed` belongs to this preset.
    #[must_use]
    pub fn selects_listed(self, listed: &BTreeSet<Self>, category: &str) -> bool {
        match self {
            Self::Strict => listed.contains(&Self::Standard) || listed.contains(&Self::Strict),
            Self::Standard => listed.contains(&Self::Standard),
            Self::Agent => {
                let base = if AGENT_STRICT.contains(&category) {
                    Self::Strict
                } else {
                    Self::Standard
                };
                base.selects_listed(listed, category)
            }
            Self::None => false,
        }
    }
}
