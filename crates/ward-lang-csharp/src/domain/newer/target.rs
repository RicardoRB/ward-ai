//! One target framework of a project, as far as the newer forms tell them apart: the symbols its
//! build defines and the C# version it compiles with when the project names none.

/// The .NET Framework versions that have a moniker, as `net<digits>` writes them.
const NET_FRAMEWORK: [u32; 16] = [11, 20, 35, 40, 403, 45, 451, 452, 46, 461, 462, 47, 471, 472, 48, 481];
const NET_STANDARD: [(u32, u32); 8] = [(1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6), (2, 0)];
const NET_STANDARD_LAST: (u32, u32) = (2, 1);
const NET_CORE_APP: [(u32, u32); 7] = [(1, 0), (1, 1), (2, 0), (2, 1), (2, 2), (3, 0), (3, 1)];
/// The first .NET release with the `net<major>.<minor>` monikers.
const FIRST_UNIFIED: u32 = 5;
/// .NET N compiles C# N + 4 by default.
const NET_LANGUAGE_OFFSET: u32 = 4;
/// The default C# version of .NET Core 3 and .NET Standard 2.1.
const CORE_3_LANGUAGE: u32 = 8;
/// The default C# version of the older targets.
const OLDER_LANGUAGE: u32 = 7;

/// A target framework.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    /// .NET Framework, by the digits of its moniker: `net472` is 472.
    Framework(u32),
    Standard(u32, u32),
    CoreApp(u32, u32),
    /// .NET 5 and later.
    Net(u32),
}

/// The .NET Framework version of the digits as a comparable number: `net48` is 4.8.0.
pub(super) const fn padded(digits: u32) -> u32 {
    if digits < 100 { digits * 10 } else { digits }
}

impl Target {
    /// The target of `moniker`, which may name a platform (`net8.0-windows`); none for one this
    /// module does not know.
    pub(super) fn of(moniker: &str) -> Option<Self> {
        let moniker = moniker.trim().to_ascii_lowercase();
        let moniker = moniker.split('-').next().unwrap_or_default();
        if let Some(version) = moniker.strip_prefix("netcoreapp") {
            let found = pair(version)?;
            return NET_CORE_APP.contains(&found).then_some(Self::CoreApp(found.0, found.1));
        }
        if let Some(version) = moniker.strip_prefix("netstandard") {
            let found = pair(version)?;
            return (NET_STANDARD.contains(&found) || found == NET_STANDARD_LAST).then_some(Self::Standard(found.0, found.1));
        }
        let version = moniker.strip_prefix("net")?;
        if version.contains('.') {
            let (major, _) = pair(version)?;
            return (major >= FIRST_UNIFIED).then_some(Self::Net(major));
        }
        let digits = version.parse().ok()?;
        NET_FRAMEWORK.contains(&digits).then_some(Self::Framework(digits))
    }

    /// The major version of C# that a build of this target uses when the project names none.
    pub(super) const fn default_language(self) -> u32 {
        match self {
            Self::Net(major) => major + NET_LANGUAGE_OFFSET,
            Self::CoreApp(3, _) | Self::Standard(2, 1) => CORE_3_LANGUAGE,
            Self::CoreApp(..) | Self::Standard(..) | Self::Framework(_) => OLDER_LANGUAGE,
        }
    }

    /// Whether a build of this target defines `symbol`; none for a symbol that the framework does
    /// not decide, such as `DEBUG` or one the project defines.
    pub(super) fn defines(self, symbol: &str) -> Option<bool> {
        let (name, or_greater) = symbol.strip_suffix("_OR_GREATER").map_or((symbol, false), |name| (name, true));
        match name {
            "NETFRAMEWORK" if !or_greater => return Some(matches!(self, Self::Framework(_))),
            "NETSTANDARD" if !or_greater => return Some(matches!(self, Self::Standard(..))),
            "NETCOREAPP" if !or_greater => return Some(matches!(self, Self::CoreApp(..) | Self::Net(_))),
            "NET" if !or_greater => return Some(matches!(self, Self::Net(_))),
            _ => {}
        }
        if let Some(version) = name.strip_prefix("NETSTANDARD") {
            let asked = underscored(version)?;
            return Some(matches!(self, Self::Standard(major, minor) if reaches((major, minor), asked, or_greater)));
        }
        if let Some(version) = name.strip_prefix("NETCOREAPP") {
            let asked = underscored(version)?;
            return Some(match self {
                Self::CoreApp(major, minor) => reaches((major, minor), asked, or_greater),
                Self::Net(_) => or_greater,
                Self::Framework(_) | Self::Standard(..) => false,
            });
        }
        let version = name.strip_prefix("NET")?;
        if version.contains('_') {
            let asked = underscored(version)?;
            return Some(matches!(self, Self::Net(major) if reaches((major, 0), asked, or_greater)));
        }
        let asked: u32 = version.parse().ok().filter(|digits| NET_FRAMEWORK.contains(digits))?;
        Some(matches!(self, Self::Framework(digits) if if or_greater { padded(digits) >= padded(asked) } else { digits == asked }))
    }

    /// The framework symbols a build of this target defines.
    pub(super) fn symbols(self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let versions = |prefix: &str, list: &[(u32, u32)], own: (u32, u32), found: &mut Vec<String>| {
            found.push(format!("{prefix}{}_{}", own.0, own.1));
            found.extend(list.iter().filter(|other| **other <= own).map(|(major, minor)| format!("{prefix}{major}_{minor}_OR_GREATER")));
        };
        match self {
            Self::Framework(digits) => {
                found.extend(["NETFRAMEWORK".to_owned(), format!("NET{digits}")]);
                found.extend(NET_FRAMEWORK.iter().filter(|other| padded(**other) <= padded(digits)).map(|other| format!("NET{other}_OR_GREATER")));
            }
            Self::Standard(major, minor) => {
                found.push("NETSTANDARD".to_owned());
                let all: Vec<(u32, u32)> = NET_STANDARD.iter().copied().chain([NET_STANDARD_LAST]).collect();
                versions("NETSTANDARD", &all, (major, minor), &mut found);
            }
            Self::CoreApp(major, minor) => {
                found.push("NETCOREAPP".to_owned());
                versions("NETCOREAPP", &NET_CORE_APP, (major, minor), &mut found);
            }
            Self::Net(major) => {
                found.extend(["NET".to_owned(), "NETCOREAPP".to_owned(), format!("NET{major}_0")]);
                found.extend((FIRST_UNIFIED..=major).map(|other| format!("NET{other}_0_OR_GREATER")));
                found.extend(NET_CORE_APP.iter().map(|(major, minor)| format!("NETCOREAPP{major}_{minor}_OR_GREATER")));
            }
        }
        found
    }
}

fn reaches(own: (u32, u32), asked: (u32, u32), or_greater: bool) -> bool {
    if or_greater { own >= asked } else { own == asked }
}

/// `3.1` as a pair.
fn pair(version: &str) -> Option<(u32, u32)> {
    let (major, minor) = version.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// `3_1` as a pair.
fn underscored(version: &str) -> Option<(u32, u32)> {
    let (major, minor) = version.split_once('_')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moniker_names_its_target() {
        for (moniker, target) in [("net8.0", Some(Target::Net(8))), ("net10.0-windows10.0", Some(Target::Net(10))), ("net48", Some(Target::Framework(48))), ("netstandard2.0", Some(Target::Standard(2, 0))), ("netcoreapp3.1", Some(Target::CoreApp(3, 1))), ("net49", None), ("uap10.0", None), ("netstandard3.0", None), ("net4.8", None)] {
            assert_eq!(Target::of(moniker), target, "{moniker}");
        }
    }

    #[test]
    fn a_target_defines_the_symbols_of_its_sdk_and_leaves_the_others_open() {
        for target in [Target::Framework(462), Target::Standard(2, 0), Target::CoreApp(3, 1), Target::Net(8)] {
            for symbol in target.symbols() {
                assert_eq!(target.defines(&symbol), Some(true), "{target:?} {symbol}");
            }
        }
        let net8 = Target::Net(8);
        assert_eq!((net8.defines("NETFRAMEWORK"), net8.defines("NET9_0_OR_GREATER"), net8.defines("NET6_0"), net8.defines("NET48")), (Some(false), Some(false), Some(false), Some(false)));
        assert_eq!((net8.defines("DEBUG"), net8.defines("NET_45"), net8.defines("WINDOWS"), net8.defines("NETFX_CORE")), (None, None, None, None));
        assert_eq!(Target::Framework(48).defines("NET45_OR_GREATER"), Some(true));
        assert_eq!(Target::Framework(45).defines("NET451_OR_GREATER"), Some(false));
        assert_eq!(Target::Framework(40).defines("NET35_OR_GREATER"), Some(true));
    }
}
