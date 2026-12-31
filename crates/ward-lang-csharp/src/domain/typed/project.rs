//! What the typed rules read of the project file: the language version and the runtime the
//! project targets. A value the project does not write, or one this module cannot read, is unknown
//! and the rule that needs it reports nothing.

use crate::domain::newer::lowest_language;
use ward_analysis_api::domain::types::{ProjectProperties, UnitTypeFacts};

/// C# language majors that rules gate on.
pub(super) const CSHARP_7: u32 = 7;
pub(super) const CSHARP_8: u32 = 8;
pub(super) const CSHARP_9: u32 = 9;
pub(super) const CSHARP_12: u32 = 12;
pub(super) const CSHARP_13: u32 = 13;
pub(super) const CSHARP_14: u32 = 14;
pub(super) const CSHARP_15: u32 = 15;

/// .NET runtime majors that rules gate on.
pub(super) const NET_7: u32 = 7;
pub(super) const NET_8: u32 = 8;
pub(super) const NET_9: u32 = 9;

/// The first .NET version of the unified platform (`net5.0`).
const FIRST_UNIFIED_NET: u32 = 5;

/// How far the default C# version of a unified .NET version is from its major: .NET 5 compiles C# 9.
const NET_TO_CSHARP_OFFSET: u32 = 4;

/// The major version of C# the file is compiled with: the `LangVersion` the project writes, else
/// the default of the lowest framework it targets. None when the project, the version or a
/// framework is not known (`latest` and `preview` depend on the compiler that builds it, and a
/// value with `$(` is one the build computes or a condition decides).
pub(super) fn lang_major(types: &UnitTypeFacts) -> Option<u32> {
    let project = types.project()?;
    match project.lang_version.as_deref() {
        Some(written) => written_version(written),
        None => default_version(project),
    }
}

/// The same as [`lang_major`] by what every project that compiles the file is built for, linked
/// sources included, as the rules that propose a newer form read it.
pub(super) fn built_lang_major(types: &UnitTypeFacts) -> Option<u32> {
    types.build().and_then(lowest_language)
}

fn written_version(written: &str) -> Option<u32> {
    let written = written.trim();
    if written.contains("$(") {
        return None;
    }
    written.split('.').next()?.parse().ok()
}

fn default_version(project: &ProjectProperties) -> Option<u32> {
    let versions: Option<Vec<u32>> = project.target_frameworks.iter().map(|moniker| framework(moniker).map(Framework::default_lang)).collect();
    versions?.into_iter().min()
}

/// A target framework moniker, as far as the rules tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Framework {
    /// `net5.0` and later: the unified .NET, with its major version.
    Net(u32),
    /// `netcoreapp3.0` and `netcoreapp3.1`.
    CoreApp3,
    /// `netstandard2.1`.
    Standard21,
    /// Every older target: .NET Framework, `netstandard2.0` and `netcoreapp2.x`.
    Older,
}

impl Framework {
    fn default_lang(self) -> u32 {
        match self {
            Self::Net(major) => major + NET_TO_CSHARP_OFFSET,
            Self::CoreApp3 | Self::Standard21 => CSHARP_8,
            Self::Older => CSHARP_7,
        }
    }
}

/// The framework of a moniker, none for one the module does not know.
pub(super) fn framework(moniker: &str) -> Option<Framework> {
    let moniker = moniker.trim().to_ascii_lowercase();
    let moniker = moniker.split('-').next().unwrap_or_default();
    if let Some(version) = moniker.strip_prefix("netcoreapp") {
        return Some(if version.starts_with('3') { Framework::CoreApp3 } else { Framework::Older });
    }
    if let Some(version) = moniker.strip_prefix("netstandard") {
        return Some(if version == "2.1" { Framework::Standard21 } else { Framework::Older });
    }
    let version = moniker.strip_prefix("net")?;
    if version.contains('.') {
        let major: u32 = version.split('.').next()?.parse().ok()?;
        return (major >= FIRST_UNIFIED_NET).then_some(Framework::Net(major));
    }
    (version.len() >= 2 && version.chars().all(|c| c.is_ascii_digit())).then_some(Framework::Older)
}

/// The frameworks the project targets, none when it targets nothing or one that is not known.
pub(super) fn frameworks(types: &UnitTypeFacts) -> Option<Vec<Framework>> {
    let project = types.project()?;
    let found: Option<Vec<Framework>> = project.target_frameworks.iter().map(|moniker| framework(moniker)).collect();
    found.filter(|list| !list.is_empty())
}

/// Whether every framework the project targets is .NET `major` or later.
pub(super) fn runtime_at_least(types: &UnitTypeFacts, major: u32) -> bool {
    frameworks(types).is_some_and(|list| list.iter().all(|f| matches!(f, Framework::Net(m) if *m >= major)))
}

/// Whether every framework the project targets has `System.Range` and `System.HashCode`: .NET Core 3.0 and later,
/// `netstandard2.1` and later.
pub(super) fn core3_or_later(types: &UnitTypeFacts) -> bool {
    frameworks(types).is_some_and(|list| list.iter().all(|f| matches!(f, Framework::Net(_) | Framework::CoreApp3 | Framework::Standard21)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(frameworks: &[&str], lang: Option<&str>) -> UnitTypeFacts {
        UnitTypeFacts::default().with_project(Some(ProjectProperties {
            target_frameworks: frameworks.iter().map(|f| (*f).to_owned()).collect(),
            lang_version: lang.map(str::to_owned),
            ..ProjectProperties::default()
        }))
    }

    #[test]
    fn the_language_version_is_the_one_written_or_the_default_of_the_lowest_framework() {
        assert_eq!(lang_major(&types(&["net8.0"], None)), Some(12));
        assert_eq!(lang_major(&types(&["net8.0", "netstandard2.0"], None)), Some(7));
        assert_eq!(lang_major(&types(&["net8.0"], Some("7.3"))), Some(7));
        assert_eq!(lang_major(&types(&["net8.0"], Some("latest"))), None);
        assert_eq!(lang_major(&types(&["net8.0"], Some("$(Lang)"))), None);
        assert_eq!(lang_major(&types(&["net8.0"], Some("12.$(Minor)"))), None);
        assert_eq!(lang_major(&types(&["net9.0-windows"], None)), Some(13));
        assert_eq!(lang_major(&types(&["net48"], None)), Some(7));
        assert_eq!(lang_major(&types(&["unknown1"], None)), None);
        assert_eq!(lang_major(&UnitTypeFacts::default()), None);
    }

    #[test]
    fn the_runtime_and_the_hash_code_type_follow_every_target_framework() {
        assert!(runtime_at_least(&types(&["net9.0"], None), 9));
        assert!(!runtime_at_least(&types(&["net9.0", "net8.0"], None), 9));
        assert!(!runtime_at_least(&types(&["netstandard2.1"], None), 9));
        assert!(core3_or_later(&types(&["netcoreapp3.1", "netstandard2.1"], None)));
        assert!(!core3_or_later(&types(&["netstandard2.0"], None)));
        assert!(!core3_or_later(&types(&["net8.0", "net48"], None)));
        assert!(!core3_or_later(&UnitTypeFacts::default()));
    }
}
