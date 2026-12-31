//! What the manifests allow the facts of a file to suggest: a form newer than the package's
//! `rust-version` is not suggested. Nothing runs `cargo`: a package that states no version, or one
//! that cannot be read, is taken to build on the current toolchain.
use std::collections::BTreeMap;
use ward_analysis_engine::domain::rule::rust_version;

/// The manifests, parsed once for every file of the project.
pub(in crate::infrastructure::facts) type Parsed = rust_version::Manifests;

/// Parses the `Cargo.toml` files; one that does not parse is left out.
pub(in crate::infrastructure::facts) fn parse(manifests: &BTreeMap<String, String>) -> Parsed {
    rust_version::parse(manifests)
}

/// Whether the package of the file at `path` may use what Rust `version` added, numbered as
/// [`rust_version::of_file`] numbers it.
pub(in crate::infrastructure::facts) fn allows(parsed: &Parsed, path: &str, version: u32) -> bool {
    rust_version::of_file(parsed, path).is_none_or(|have| have >= version)
}

/// The first Rust with `as_chunks`, 1.88.
pub(in crate::infrastructure::facts) const AS_CHUNKS_VERSION: u32 = 188;
/// The first Rust with inline captures, 1.58.
const CAPTURES_VERSION: u32 = 158;
/// The first edition in which `panic!` formats a lone string literal.
const FORMATTING_PANIC_EDITION: u32 = 2021;

/// Which format macros of a file may capture their arguments inline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::facts) enum Captures {
    /// The package supports a Rust older than inline captures.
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
    if !allows(parsed, path, CAPTURES_VERSION) {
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
    let Some((directory, package)) = rust_version::package_of(parsed, path) else { return true };
    let written = match package.get("package").and_then(|package| package.get("edition")) {
        Some(inherited) if inherited.get("workspace").and_then(toml::Value::as_bool) == Some(true) => rust_version::inherited_key(parsed, directory, "edition"),
        written => written,
    };
    written.and_then(toml::Value::as_str).and_then(|edition| edition.parse::<u32>().ok()).is_some_and(|edition| edition >= FORMATTING_PANIC_EDITION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifests(files: &[(&str, &str)]) -> BTreeMap<String, String> {
        files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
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
