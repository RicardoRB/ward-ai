//! A Ward release as `major.minor.patch`, the unit of `preset-version` in `ward-rules.toml` and of
//! `preset-since` in a rule row.
use std::fmt;

/// A Ward release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetVersion(u32, u32, u32);

impl PresetVersion {
    /// The first release that supports `preset-version`; a rule with no `preset-since` entered its
    /// presets in it.
    pub const FIRST: Self = Self(0, 14, 0);

    /// The version written as `major.minor.patch`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse::<u32>().ok()).flatten()
        });
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// The release of this binary, or [`Self::FIRST`] while the workspace still builds an earlier one.
    #[must_use]
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).map_or(Self::FIRST, |version| version.max(Self::FIRST))
    }
}

impl fmt::Display for PresetVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[cfg(test)]
mod tests {
    use super::PresetVersion;

    #[test]
    fn a_version_is_three_numbers_and_orders_by_number() {
        let parsed = |text| PresetVersion::parse(text);
        assert_eq!(parsed("0.14.0"), Some(PresetVersion::FIRST));
        assert!(parsed("0.14.10") > parsed("0.14.9"));
        for wrong in ["", "0.14", "0.14.0.1", "v0.14.0", "0.14.x", "0.14.-1", "0..1"] {
            assert_eq!(parsed(wrong), None, "{wrong}");
        }
        assert_eq!(PresetVersion::FIRST.to_string(), "0.14.0");
        assert!(PresetVersion::current() >= PresetVersion::FIRST);
    }
}
