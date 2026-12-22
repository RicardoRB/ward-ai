//! Lookups in a TOML document that keeps the byte span of every value.

use super::paths;
use crate::domain::build_policy::BuildFileError;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

pub fn field<'a, 't>(table: &'a DeTable<'t>, key: &str) -> Option<&'a Spanned<DeValue<'t>>> {
    table.iter().find(|(name, _)| name.get_ref().as_ref() == key).map(|(_, value)| value)
}

/// The value at the dotted path (each step a table).
pub fn lookup<'a, 't>(table: &'a DeTable<'t>, path: &[&str]) -> Option<&'a Spanned<DeValue<'t>>> {
    let (first, rest) = path.split_first()?;
    let found = field(table, first)?;
    if rest.is_empty() {
        return Some(found);
    }
    lookup(found.get_ref().as_table()?, rest)
}

/// The keys of the table in document order.
pub fn keys<'a>(table: &'a DeTable<'_>) -> Vec<&'a str> {
    table.iter().map(|(name, _)| name.get_ref().as_ref()).collect()
}

/// The string at the path, when it is one.
pub fn string<'a>(table: &'a DeTable<'_>, path: &[&str]) -> Option<&'a str> {
    match lookup(table, path)?.get_ref() {
        DeValue::String(text) => Some(text.as_ref()),
        _ => None,
    }
}

/// The shown path and the text of the TOML file `file` of `dir`, or `None` when the folder has none;
/// `ecosystem` names the reader in the diagnostic.
///
/// # Errors
/// When the file cannot be read or is not valid TOML.
pub fn parse_file(root: &Path, dir: &str, file: &str, ecosystem: &str) -> Result<Option<(String, String)>, BuildFileError> {
    let path = paths::file(root, dir, file);
    if !path.is_file() {
        return Ok(None);
    }
    let shown = paths::relative(dir, file);
    log::debug!("event=build-policy-read-{ecosystem} file={shown}");
    let text = paths::read(&path, &shown)?;
    DeTable::parse(&text).map_err(|error| BuildFileError::new(&shown, &format!("not valid TOML: {}", error.message())))?;
    Ok(Some((shown, text)))
}

/// The folders of the workspace members that the array at `members` of the TOML file `file` of
/// `dir` names, with their globs read; none when the file or the array is missing.
///
/// # Errors
/// When the file cannot be read or is not valid TOML.
pub fn workspace_members(root: &Path, dir: &str, file: &str, ecosystem: &str, members: &[&str]) -> Result<Vec<String>, BuildFileError> {
    let Some((_, text)) = parse_file(root, dir, file, ecosystem)? else { return Ok(Vec::new()) };
    let Ok(document) = DeTable::parse(&text) else { return Ok(Vec::new()) };
    let Some(DeValue::Array(listed)) = lookup(document.get_ref(), members).map(Spanned::get_ref) else { return Ok(Vec::new()) };
    let patterns: Vec<String> = listed.iter().filter_map(|item| if let DeValue::String(text) = item.get_ref() { Some(text.as_ref().to_owned()) } else { None }).collect();
    Ok(paths::workspace_members(root, dir, &patterns, file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn workspace_members_read_the_array_at_the_given_path_and_skip_what_is_not_a_string() {
        let root = std::env::temp_dir().join(format!("ward-tomltree-members-{}", std::process::id()));
        for member in ["one", "two"] {
            fs::create_dir_all(root.join(member)).expect("member folder");
            fs::write(root.join(member).join("x.toml"), "").expect("member file");
        }
        fs::write(root.join("x.toml"), "[a]\nmembers = [\"one\", 7, \"two\"]\n[b]\nmembers = \"one\"\n").expect("root file");
        assert_eq!(workspace_members(&root, "", "x.toml", "test", &["a", "members"]).expect("members"), ["one", "two"]);
        assert!(workspace_members(&root, "", "x.toml", "test", &["b", "members"]).expect("not an array").is_empty());
        assert!(workspace_members(&root, "", "x.toml", "test", &["c", "members"]).expect("no such path").is_empty());
        assert!(workspace_members(&root, "", "missing.toml", "test", &["a", "members"]).expect("no file").is_empty());
        fs::remove_dir_all(root).expect("the project folder is removed");
    }
}
