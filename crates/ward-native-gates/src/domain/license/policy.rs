//! The `allow` or `deny` list of the `license` gate, applied to an SPDX expression.

use super::LicenseExpression;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Deny,
    Allow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseSettings {
    pub mode: Mode,
    pub patterns: Vec<String>,
    pub exceptions: Vec<String>,
    /// Lower-case scope names; empty means every scope.
    pub scopes: Vec<String>,
    pub unknown_fails: bool,
}

impl LicenseSettings {
    pub const DEFAULT_DENY: [&'static str; 2] = ["GPL-*", "AGPL-*"];
    pub const DEFAULT_EXCEPTIONS: [&'static str; 1] = ["Classpath-exception-2.0"];

    pub fn defaults() -> LicenseSettings {
        LicenseSettings {
            mode: Mode::Deny,
            patterns: Self::DEFAULT_DENY.iter().map(|s| (*s).to_owned()).collect(),
            exceptions: Self::DEFAULT_EXCEPTIONS.iter().map(|s| (*s).to_owned()).collect(),
            scopes: Vec::new(),
            unknown_fails: true,
        }
    }

    /// An SPDX identifier, optionally ending in `*`.
    pub fn valid_pattern(pattern: &str) -> bool {
        let body = pattern.strip_suffix('*').unwrap_or(pattern);
        let mut chars = body.chars();
        chars.next().is_some_and(|first| first.is_ascii_alphanumeric())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '_' | '+' | '-'))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Denied,
    NotAllowed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseVerdict {
    pub outcome: Outcome,
    pub entry: String,
    pub license: String,
}

impl LicenseVerdict {
    pub fn passed() -> LicenseVerdict {
        LicenseVerdict { outcome: Outcome::Passed, entry: String::new(), license: String::new() }
    }

    pub fn ok(&self) -> bool {
        self.outcome == Outcome::Passed
    }
}

pub struct LicensePolicy {
    settings: LicenseSettings,
}

impl LicensePolicy {
    pub fn new(settings: LicenseSettings) -> LicensePolicy {
        LicensePolicy { settings }
    }

    pub fn check(&self, expression: &LicenseExpression) -> LicenseVerdict {
        match expression {
            LicenseExpression::Term { id, exception } => match self.settings.mode {
                Mode::Deny => self.deny_term(id, exception.as_deref()),
                Mode::Allow => self.allow_term(id),
            },
            LicenseExpression::And(left, right) => {
                let first = self.check(left);
                if first.ok() { self.check(right) } else { first }
            }
            LicenseExpression::Or(left, right) => {
                let first = self.check(left);
                if first.ok() {
                    return first;
                }
                let second = self.check(right);
                if second.ok() { second } else { first }
            }
        }
    }

    fn deny_term(&self, id: &str, exception: Option<&str>) -> LicenseVerdict {
        if exception.is_some_and(|exception| listed(&self.settings.exceptions, exception)) {
            return LicenseVerdict::passed();
        }
        self.settings
            .patterns
            .iter()
            .find(|pattern| matches(pattern, id))
            .map_or_else(LicenseVerdict::passed, |pattern| LicenseVerdict {
                outcome: Outcome::Denied,
                entry: format!("deny {pattern}"),
                license: id.to_owned(),
            })
    }

    fn allow_term(&self, id: &str) -> LicenseVerdict {
        if listed(&self.settings.patterns, id) {
            return LicenseVerdict::passed();
        }
        // Java prints the list as `[a, b]`.
        LicenseVerdict {
            outcome: Outcome::NotAllowed,
            entry: format!("allow [{}]", self.settings.patterns.join(", ")),
            license: id.to_owned(),
        }
    }
}

fn listed(entries: &[String], id: &str) -> bool {
    entries.iter().any(|entry| matches(entry, id))
}

fn matches(pattern: &str, id: &str) -> bool {
    let wanted = pattern.to_lowercase();
    let actual = id.to_lowercase();
    wanted.strip_suffix('*').map_or(wanted == actual, |prefix| actual.starts_with(prefix))
}
