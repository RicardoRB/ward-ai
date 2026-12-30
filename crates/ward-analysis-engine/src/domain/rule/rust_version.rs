//! The `rust-version` of the package a Rust file belongs to, read from `Cargo.toml` texts as Cargo
//! reads it. It is the one reader of that key: the rules that only advise what a version has, and
//! the facts that suggest a newer form, both ask it.

use super::target_version;
use std::collections::BTreeMap;
use toml::{Table, Value};
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The most numbers a version has: major, minor and patch.
const VERSION_PARTS: usize = 3;

/// The manifests of a project, each with the directory it sits in (`""` for the root).
pub type Manifests = Vec<(String, Table)>;

/// Parses the `Cargo.toml` files of `texts`, by path; one that does not parse is left out.
#[must_use]
pub fn parse(texts: &BTreeMap<String, String>) -> Manifests {
    texts
        .iter()
        .filter_map(|(file, text)| {
            let directory = file.strip_suffix("Cargo.toml")?.trim_end_matches('/').to_owned();
            Some((directory, text.parse::<Table>().ok()?))
        })
        .collect()
}

/// The `rust-version` of the deepest package above `path`, numbered as
/// [`target_version::parse`] numbers it. None when the package states none, or states one that
/// cannot be read, so that no caller guesses a version.
#[must_use]
pub fn of_file(manifests: &[(String, Table)], path: &str) -> Option<u32> {
    let (directory, package) = package_of(manifests, path)?;
    let written = package.get("package")?.get("rust-version")?;
    let value = if written.get("workspace").and_then(Value::as_bool) == Some(true) {
        match named_root(directory, package) {
            Some(root) => workspace_value(&manifests.iter().find(|(at, _)| *at == root)?.1, "rust-version")?,
            None => inherited_key(manifests, directory, "rust-version")?,
        }
    } else {
        written
    };
    let value = value.as_str().filter(|text| is_bare_version(text))?;
    target_version::parse(AnalysisLanguage::Rust, value)
}

/// Whether Cargo accepts `text` as a `rust-version`: one to three numbers, with no operator, wildcard or pre-release.
fn is_bare_version(text: &str) -> bool {
    let number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    text.split('.').count() <= VERSION_PARTS && text.split('.').all(number)
}

/// The directory that `package.workspace` of the manifest in `directory` names as its workspace root, if it does.
/// None also for a path that leaves the project.
#[must_use]
pub fn named_root(directory: &str, manifest: &Table) -> Option<String> {
    let written = manifest.get("package")?.get("workspace")?.as_str()?.replace('\\', "/");
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

fn workspace_value<'a>(root: &'a Table, key: &str) -> Option<&'a Value> {
    root.get("workspace")?.get("package")?.get(key)
}

/// The deepest package above `path`, with its directory.
#[must_use]
pub fn package_of<'a>(manifests: &'a [(String, Table)], path: &str) -> Option<&'a (String, Table)> {
    let above = |directory: &str| directory.is_empty() || path.starts_with(&format!("{directory}/"));
    manifests.iter().filter(|(directory, table)| above(directory) && table.contains_key("package")).max_by_key(|(directory, _)| directory.len())
}

/// The `[workspace.package]` value `key` of the deepest workspace root at or above `member`.
#[must_use]
pub fn inherited_key<'a>(manifests: &'a [(String, Table)], member: &str, key: &str) -> Option<&'a Value> {
    let above = |directory: &str| directory.is_empty() || member == directory || member.starts_with(&format!("{directory}/"));
    let root = manifests.iter().filter(|(directory, table)| above(directory) && table.contains_key("workspace")).max_by_key(|(directory, _)| directory.len());
    root.and_then(|(_, table)| workspace_value(table, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifests(files: &[(&str, &str)]) -> Manifests {
        parse(&files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect())
    }

    #[test]
    fn a_package_without_a_version_states_none() {
        let files = manifests(&[("Cargo.toml", "[package]\nname = \"a\"\nedition = \"2015\"\n")]);
        assert_eq!(of_file(&files, "src/lib.rs"), None);
        assert_eq!(of_file(&Manifests::new(), "src/lib.rs"), None);
    }

    #[test]
    fn the_version_of_the_deepest_package_above_the_file_counts() {
        let files = manifests(&[
            ("Cargo.toml", "[package]\nname = \"a\"\nrust-version = \"1.60\"\n"),
            ("member/Cargo.toml", "[package]\nname = \"b\"\nrust-version = \"1.88.1\"\n"),
            ("silent/Cargo.toml", "[package]\nname = \"c\"\n"),
        ]);
        assert_eq!(of_file(&files, "src/lib.rs"), Some(160));
        assert_eq!(of_file(&files, "member/src/lib.rs"), Some(188));
        assert_eq!(of_file(&files, "silent/src/lib.rs"), None, "a member does not take the version of the package above it");
    }

    #[test]
    fn an_inherited_version_comes_from_the_workspace_root() {
        let files = manifests(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nrust-version = \"1.75\"\n"),
            ("m/Cargo.toml", "[package]\nname = \"m\"\nrust-version.workspace = true\n"),
            ("n/Cargo.toml", "[package]\nname = \"n\"\nrust-version = { workspace = true }\n"),
        ]);
        assert_eq!(of_file(&files, "m/src/lib.rs"), Some(175));
        assert_eq!(of_file(&files, "n/src/lib.rs"), Some(175));
    }

    #[test]
    fn a_package_may_name_its_workspace_root_by_path() {
        let files = manifests(&[
            ("ws/Cargo.toml", "[workspace]\n[workspace.package]\nrust-version = \"1.70\"\n"),
            ("m/Cargo.toml", "[package]\nname = \"m\"\nworkspace = \"../ws\"\nrust-version.workspace = true\n"),
        ]);
        assert_eq!(of_file(&files, "m/src/lib.rs"), Some(170));
    }

    #[test]
    fn a_version_that_cannot_be_read_counts_as_not_stated() {
        let unreadable = ["\"latest\"", "1.60", "\"1.x\"", "\"1.*\"", "\"1.50.0-nightly\"", "\">=1.60\"", "\"1.60.0.1\""];
        for package in unreadable.map(|value| format!("rust-version = {value}\n")).into_iter().chain(["rust-version.workspace = true\n".to_owned()]) {
            let files = manifests(&[("Cargo.toml", &format!("[package]\nname = \"a\"\n{package}"))]);
            assert_eq!(of_file(&files, "src/lib.rs"), None, "{package}");
        }
    }
}
