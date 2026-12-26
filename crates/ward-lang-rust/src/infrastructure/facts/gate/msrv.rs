//! The minimum Rust version of the package a file belongs to, read from the `Cargo.toml` files Ward
//! holds. A lint that suggests an API newer than the version a package supports reads it. Nothing
//! runs `cargo`: a package that names no `rust-version` is taken to build on the current toolchain,
//! as the lint does when no minimum is configured.
use std::collections::BTreeMap;

/// What the manifests say of the version a file's package supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::facts) enum Minimum {
    /// No `rust-version` anywhere above the file: the current toolchain.
    Current,
    /// `rust-version = "<major>.<minor>"`.
    AtLeast(u32, u32),
    /// A `rust-version` that cannot be read, or an inheritance that leads nowhere.
    Unknown,
}

impl Minimum {
    /// Whether a feature added in Rust `major.minor` may be used: every case but an unreadable one.
    pub(in crate::infrastructure::facts) fn allows(self, major: u32, minor: u32) -> bool {
        match self {
            Self::Current => true,
            Self::AtLeast(have_major, have_minor) => (have_major, have_minor) >= (major, minor),
            Self::Unknown => false,
        }
    }
}

/// The manifests, each with the directory it sits in, parsed once for every file of the project.
pub(in crate::infrastructure::facts) type Parsed = Vec<(String, toml::Table)>;

/// Parses the `Cargo.toml` files; one that does not parse is left out.
pub(in crate::infrastructure::facts) fn parse(manifests: &BTreeMap<String, String>) -> Parsed {
    manifests
        .iter()
        .filter_map(|(file, text)| {
            let directory = file.strip_suffix("Cargo.toml")?.trim_end_matches('/').to_owned();
            Some((directory, text.parse::<toml::Table>().ok()?))
        })
        .collect()
}

/// The minimum version of the package whose directory is the deepest one above `path`.
pub(in crate::infrastructure::facts) fn of_file(parsed: &Parsed, path: &str) -> Minimum {
    let above = |directory: &str| directory.is_empty() || path.starts_with(&format!("{directory}/"));
    let Some((directory, package)) = parsed.iter().filter(|(directory, table)| above(directory) && table.contains_key("package")).max_by_key(|(directory, _)| directory.len()) else {
        return Minimum::Current;
    };
    match package.get("package").and_then(|package| package.get("rust-version")) {
        None => Minimum::Current,
        Some(toml::Value::String(version)) => read(version),
        Some(inherited) if inherited.get("workspace").and_then(toml::Value::as_bool) == Some(true) => workspace(parsed, directory),
        Some(_) => Minimum::Unknown,
    }
}

/// The `[workspace.package]` version of the deepest workspace root at or above `member`.
fn workspace(parsed: &[(String, toml::Table)], member: &str) -> Minimum {
    let above = |directory: &str| directory.is_empty() || member == directory || member.starts_with(&format!("{directory}/"));
    let root = parsed.iter().filter(|(directory, table)| above(directory) && table.contains_key("workspace")).max_by_key(|(directory, _)| directory.len());
    match root.and_then(|(_, table)| table.get("workspace")?.get("package")?.get("rust-version")) {
        Some(toml::Value::String(version)) => read(version),
        _ => Minimum::Unknown,
    }
}

/// `1.88` or `1.88.0`, as Cargo accepts it.
fn read(version: &str) -> Minimum {
    let mut parts = version.trim().split('.');
    match (parts.next().and_then(|major| major.parse().ok()), parts.next().and_then(|minor| minor.parse().ok())) {
        (Some(major), Some(minor)) => Minimum::AtLeast(major, minor),
        _ => Minimum::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifests(files: &[(&str, &str)]) -> BTreeMap<String, String> {
        files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
    }

    #[test]
    fn a_package_without_a_version_builds_on_the_current_toolchain() {
        let files = manifests(&[("Cargo.toml", "[package]\nname = \"a\"\n")]);
        assert_eq!(of_file(&parse(&files), "src/lib.rs"), Minimum::Current);
        assert_eq!(of_file(&parse(&BTreeMap::new()), "src/lib.rs"), Minimum::Current);
    }

    #[test]
    fn the_version_of_the_deepest_package_above_the_file_counts() {
        let files = manifests(&[
            ("Cargo.toml", "[package]\nname = \"a\"\nrust-version = \"1.70\"\n"),
            ("member/Cargo.toml", "[package]\nname = \"b\"\nrust-version = \"1.88.0\"\n"),
        ]);
        assert_eq!(of_file(&parse(&files), "src/lib.rs"), Minimum::AtLeast(1, 70));
        assert_eq!(of_file(&parse(&files), "member/src/lib.rs"), Minimum::AtLeast(1, 88));
        assert!(Minimum::AtLeast(1, 88).allows(1, 88));
        assert!(!Minimum::AtLeast(1, 87).allows(1, 88));
        assert!(Minimum::AtLeast(2, 0).allows(1, 88));
    }

    #[test]
    fn an_inherited_version_comes_from_the_workspace_root() {
        let files = manifests(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nrust-version = \"1.75\"\n"),
            ("m/Cargo.toml", "[package]\nname = \"m\"\nrust-version.workspace = true\n"),
            ("n/Cargo.toml", "[package]\nname = \"n\"\nrust-version = { workspace = true }\n"),
        ]);
        assert_eq!(of_file(&parse(&files), "m/src/lib.rs"), Minimum::AtLeast(1, 75));
        assert_eq!(of_file(&parse(&files), "n/src/lib.rs"), Minimum::AtLeast(1, 75));
    }

    #[test]
    fn a_version_that_cannot_be_read_allows_nothing() {
        let files = manifests(&[("Cargo.toml", "[package]\nname = \"a\"\nrust-version = \"latest\"\n")]);
        assert_eq!(of_file(&parse(&files), "src/lib.rs"), Minimum::Unknown);
        assert!(!Minimum::Unknown.allows(1, 0));
        let lost = manifests(&[("Cargo.toml", "[package]\nname = \"a\"\nrust-version.workspace = true\n")]);
        assert_eq!(of_file(&parse(&lost), "src/lib.rs"), Minimum::Unknown);
    }
}
