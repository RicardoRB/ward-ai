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

/// The minor version of the first Rust 1 with inline captures.
const CAPTURES_MINOR: u32 = 58;
/// The first edition in which `panic!` formats a lone string literal.
const FORMATTING_PANIC_EDITION: u32 = 2021;

/// Which format macros of a file may capture their arguments inline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::facts) enum Captures {
    /// The package supports a Rust older than inline captures, or the manifests cannot be read.
    None,
    /// Every format macro but `panic!`, which before the 2021 edition prints one argument as it is.
    Formatting,
    /// Every format macro.
    All,
}

impl Captures {
    /// Whether the macro called `name` may capture.
    pub(in crate::infrastructure::facts) fn in_macro(self, name: &str) -> bool {
        match self {
            Self::None => false,
            Self::Formatting => name != "panic",
            Self::All => true,
        }
    }
}

/// What the manifests allow the file at `path` to capture: inline captures came with Rust 1.58, and
/// `panic!` formats a lone string literal from the 2021 edition on.
pub(in crate::infrastructure::facts) fn captures(parsed: &Parsed, path: &str) -> Captures {
    if !of_file(parsed, path).allows(1, CAPTURES_MINOR) {
        Captures::None
    } else if formatting_panic(parsed, path) {
        Captures::All
    } else {
        Captures::Formatting
    }
}

/// Whether the package of the file is of the 2021 edition or a later one; loose files with no
/// manifest are read as the current one. A package that names no edition is of 2015.
fn formatting_panic(parsed: &Parsed, path: &str) -> bool {
    let Some((directory, package)) = package_of(parsed, path) else { return true };
    let written = match package.get("package").and_then(|package| package.get("edition")) {
        Some(inherited) if inherited.get("workspace").and_then(toml::Value::as_bool) == Some(true) => inherited_key(parsed, directory, "edition"),
        written => written,
    };
    written.and_then(toml::Value::as_str).and_then(|edition| edition.parse::<u32>().ok()).is_some_and(|edition| edition >= FORMATTING_PANIC_EDITION)
}

/// The deepest package above `path`, with its directory.
fn package_of<'a>(parsed: &'a [(String, toml::Table)], path: &str) -> Option<&'a (String, toml::Table)> {
    let above = |directory: &str| directory.is_empty() || path.starts_with(&format!("{directory}/"));
    parsed.iter().filter(|(directory, table)| above(directory) && table.contains_key("package")).max_by_key(|(directory, _)| directory.len())
}

/// The `[workspace.package]` value `key` of the deepest workspace root at or above `member`.
fn inherited_key<'a>(parsed: &'a [(String, toml::Table)], member: &str, key: &str) -> Option<&'a toml::Value> {
    let above = |directory: &str| directory.is_empty() || member == directory || member.starts_with(&format!("{directory}/"));
    let root = parsed.iter().filter(|(directory, table)| above(directory) && table.contains_key("workspace")).max_by_key(|(directory, _)| directory.len());
    root.and_then(|(_, table)| table.get("workspace")?.get("package")?.get(key))
}

/// The minimum version of the package whose directory is the deepest one above `path`.
pub(in crate::infrastructure::facts) fn of_file(parsed: &Parsed, path: &str) -> Minimum {
    let Some((directory, package)) = package_of(parsed, path) else { return Minimum::Current };
    match package.get("package").and_then(|package| package.get("rust-version")) {
        None => Minimum::Current,
        Some(toml::Value::String(version)) => read(version),
        Some(inherited) if inherited.get("workspace").and_then(toml::Value::as_bool) == Some(true) => match inherited_key(parsed, directory, "rust-version") {
            Some(toml::Value::String(version)) => read(version),
            _ => Minimum::Unknown,
        },
        Some(_) => Minimum::Unknown,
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

    #[test]
    fn inline_captures_follow_the_version_and_the_edition_of_the_package() {
        let of = |package: &str| captures(&parse(&manifests(&[("Cargo.toml", &format!("[package]\nname = \"a\"\n{package}"))])), "src/lib.rs");
        assert_eq!(of("edition = \"2021\"\n"), Captures::All);
        assert_eq!(of("edition = \"2018\"\n"), Captures::Formatting);
        assert_eq!(of(""), Captures::Formatting, "no edition is 2015");
        assert_eq!(of("edition = \"2021\"\nrust-version = \"1.57\"\n"), Captures::None);
        assert_eq!(of("edition = \"2021\"\nrust-version = \"1.58\"\n"), Captures::All);
        assert_eq!(captures(&parse(&BTreeMap::new()), "src/lib.rs"), Captures::All);
        let workspace = manifests(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nedition = \"2018\"\nrust-version = \"1.57\"\n"),
            ("m/Cargo.toml", "[package]\nname = \"m\"\nedition.workspace = true\n"),
            ("n/Cargo.toml", "[package]\nname = \"n\"\nedition = \"2021\"\nrust-version.workspace = true\n"),
        ]);
        assert_eq!(captures(&parse(&workspace), "m/src/lib.rs"), Captures::Formatting);
        assert_eq!(captures(&parse(&workspace), "n/src/lib.rs"), Captures::None);
    }
}
