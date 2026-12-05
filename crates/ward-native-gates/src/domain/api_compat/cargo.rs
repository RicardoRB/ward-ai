//! The workspace members of a `Cargo.toml`, read from its text, so that the crates of any Git
//! revision can be found without running cargo.
//!
//! shortcut: only a `members` array of string literals in the `[workspace]` table is read, with a
//! trailing `/*` as the one glob; `exclude` and other globs are not seen.

use crate::domain::patterns::compiled;
use regex::Regex;
use std::sync::OnceLock;

/// The manifest file name.
pub const MANIFEST: &str = "Cargo.toml";
/// The glob that stands for every crate directly below a directory.
pub const CHILDREN: &str = "/*";

/// The member patterns the manifest lists, such as `core` or `crates/*`.
#[must_use]
pub fn cargo_members(manifest: &str) -> Vec<String> {
    static HEADER: OnceLock<Option<Regex>> = OnceLock::new();
    static NEXT_TABLE: OnceLock<Option<Regex>> = OnceLock::new();
    static MEMBERS: OnceLock<Option<Regex>> = OnceLock::new();
    static QUOTED: OnceLock<Option<Regex>> = OnceLock::new();
    let (Some(header), Some(next_table), Some(members), Some(quoted)) = (
        compiled(&HEADER, r"(?m)^\[workspace\]\s*$"),
        compiled(&NEXT_TABLE, r"(?m)^\["),
        compiled(&MEMBERS, r"(?s)\bmembers\s*=\s*\[(.*?)\]"),
        compiled(&QUOTED, r#""([^"]+)""#),
    ) else {
        return Vec::new();
    };
    let Some(start) = header.find(manifest).map(|found| found.end()) else {
        return Vec::new();
    };
    let rest = &manifest[start..];
    let table = next_table.find(rest).map_or(rest, |next| &rest[..next.start()]);
    let Some(array) = members.captures(table).and_then(|found| found.get(1)) else {
        return Vec::new();
    };
    quoted
        .captures_iter(array.as_str())
        .filter_map(|found| found.get(1))
        .map(|member| {
            let text = member.as_str();
            text.strip_prefix("./").unwrap_or(text).trim_end_matches('/').to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_of_the_workspace_table_only() {
        let manifest = "[package]\nname = \"x\"\n[workspace]\nmembers = [\"./core\", \"crates/*\", \"tools/\"]\n[dependencies]\nmembers = [\"no\"]\n";
        assert_eq!(cargo_members(manifest), ["core", "crates/*", "tools"]);
        assert!(cargo_members("[package]\nname = \"x\"\n").is_empty());
    }
}
