//! Whether the project that builds a file targets a framework that has an API a rule suggests.
//! A project that is unknown, or a target that is not a modern `net<major>.<minor>` moniker, says
//! no: a rule that suggests a newer API stays silent unless every target has it.

use ward_analysis_api::domain::types::UnitTypeFacts;

/// The first .NET release that uses the `net<major>.<minor>` monikers.
const FIRST_UNIFIED: u32 = 5;

/// Whether the project has target frameworks and each one is `net<n>.<m>` (with an optional
/// platform) with `n` at least `major` and at least 5.
pub(super) fn targets_net(types: &UnitTypeFacts, major: u32) -> bool {
    types.project().is_some_and(|project| !project.target_frameworks.is_empty() && project.target_frameworks.iter().all(|moniker| net_major(moniker).is_some_and(|n| n >= major.max(FIRST_UNIFIED))))
}

/// The major version of `net<n>.<m>[-platform]`; none for `net48`, `netstandard2.0` and the like.
fn net_major(moniker: &str) -> Option<u32> {
    let version = moniker.strip_prefix("net")?.split('-').next()?;
    let (major, minor) = version.split_once('.')?;
    minor.parse::<u32>().ok()?;
    major.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::net_major;

    #[test]
    fn only_unified_monikers_have_a_major() {
        assert_eq!(net_major("net8.0"), Some(8));
        assert_eq!(net_major("net10.0-windows"), Some(10));
        assert_eq!(net_major("net48"), None);
        assert_eq!(net_major("netstandard2.1"), None);
        assert_eq!(net_major("netcoreapp3.1"), None);
    }
}
