//! Deprecated configuration keys (#1257). From 0.14.0 a key of `ward.toml` or `ward-rules.toml`
//! that changes name is deprecated first: the old key keeps working, moved to its replacement
//! before the file is read, and a warning on stderr names the replacement. A later minor release
//! may remove the old key; `crates/ward-cli/tests/config_format_contract.rs` checks that a key gone
//! from the committed schema was deprecated in an earlier minor release.
use toml::Table;

/// One renamed key: `key` of the table `table` of `file` is now `replacement` of the same table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeprecatedKey {
    /// `ward.toml` or `ward-rules.toml`.
    pub file: &'static str,
    /// The dotted table path (`""` for the top level); `*` matches any one name, such as the check
    /// name of `checks.*` or the group and rule of `rules.*.*`.
    pub table: &'static str,
    /// The key that is deprecated.
    pub key: &'static str,
    /// The key that replaces it, in the same table.
    pub replacement: &'static str,
    /// The release that deprecated it, as `major.minor.patch`.
    pub since: &'static str,
}

/// The keys deprecated so far. A row stays at least one minor release before the key is removed.
pub const DEPRECATED_KEYS: &[DeprecatedKey] = &[];

/// Moves every deprecated key of `table` (the file `file`) to its replacement, and returns one
/// warning for each, which names the replacement.
pub fn migrate(file: &str, table: &mut Table) -> Vec<String> {
    migrate_with(DEPRECATED_KEYS, file, table)
}

/// [`migrate`] over the given rows.
pub fn migrate_with(rows: &[DeprecatedKey], file: &str, table: &mut Table) -> Vec<String> {
    let rows: Vec<&DeprecatedKey> = rows.iter().filter(|row| row.file == file).collect();
    let mut warnings = Vec::new();
    if !rows.is_empty() {
        walk(&rows, &mut Vec::new(), table, &mut warnings);
    }
    for warning in &warnings {
        log::warn!("event=deprecated-key {warning}");
    }
    warnings
}

fn walk(rows: &[&DeprecatedKey], path: &mut Vec<String>, table: &mut Table, warnings: &mut Vec<String>) {
    let here = path.join(".");
    for row in rows.iter().filter(|row| matches(row.table, &here)) {
        let Some(value) = table.remove(row.key) else { continue };
        let replaced = table.contains_key(row.replacement);
        if !replaced {
            table.insert(row.replacement.to_owned(), value);
        }
        let place = if here.is_empty() { String::new() } else { format!("{here}.") };
        warnings.push(format!(
            "file={} key={place}{} replacement={place}{} since={}: '{place}{}' is deprecated, use '{place}{}'{}",
            row.file,
            row.key,
            row.replacement,
            row.since,
            row.key,
            row.replacement,
            if replaced { " (both are set; the new key wins)" } else { "" }
        ));
    }
    for (name, value) in table.iter_mut() {
        if let toml::Value::Table(child) = value {
            path.push(name.clone());
            walk(rows, path, child, warnings);
            path.pop();
        }
    }
}

/// True when the dotted `pattern` names the table at `path`, `*` standing for any one segment.
fn matches(pattern: &str, path: &str) -> bool {
    let (mut wanted, mut have) = (pattern.split('.'), path.split('.'));
    loop {
        match (wanted.next(), have.next()) {
            (None, None) => return true,
            (Some(want), Some(got)) if want == "*" || want == got => {}
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: DeprecatedKey = DeprecatedKey { file: "ward.toml", table: "", key: "old", replacement: "new", since: "0.14.0" };
    const NESTED: DeprecatedKey = DeprecatedKey { file: "ward.toml", table: "checks.*", key: "cmd", replacement: "command", since: "0.14.0" };

    fn table(text: &str) -> Table {
        text.parse().expect("toml")
    }

    #[test]
    fn a_deprecated_key_moves_to_its_replacement_and_the_warning_names_it() {
        let mut file = table("version = 2\nold = 7\n");
        let warnings = migrate_with(&[TOP], "ward.toml", &mut file);
        assert_eq!(file, table("version = 2\nnew = 7\n"));
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("'old' is deprecated, use 'new'") && warnings[0].contains("since=0.14.0"), "{warnings:?}");
    }

    #[test]
    fn a_wildcard_table_reaches_every_check_and_names_the_path() {
        let mut file = table("version = 2\n[checks.a]\ncmd = \"x\"\n[checks.b]\ncmd = \"y\"\n[checks.c]\ncommand = \"z\"\n");
        let warnings = migrate_with(&[NESTED], "ward.toml", &mut file);
        assert_eq!(file, table("version = 2\n[checks.a]\ncommand = \"x\"\n[checks.b]\ncommand = \"y\"\n[checks.c]\ncommand = \"z\"\n"));
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("'checks.a.cmd' is deprecated, use 'checks.a.command'"), "{warnings:?}");
    }

    #[test]
    fn when_both_keys_are_set_the_new_one_wins_and_the_old_one_is_dropped() {
        let mut file = table("old = 1\nnew = 2\n");
        let warnings = migrate_with(&[TOP], "ward.toml", &mut file);
        assert_eq!(file, table("new = 2\n"));
        assert!(warnings[0].ends_with("(both are set; the new key wins)"), "{warnings:?}");
    }

    #[test]
    fn rows_of_another_file_and_files_without_the_key_stay_silent() {
        let mut file = table("old = 1\n");
        assert!(migrate_with(&[TOP], "ward-rules.toml", &mut file).is_empty());
        assert_eq!(file, table("old = 1\n"));
        let mut clean = table("new = 1\n");
        assert!(migrate_with(&[TOP, NESTED], "ward.toml", &mut clean).is_empty());
    }

    #[test]
    fn the_shipped_table_is_well_formed() {
        for row in DEPRECATED_KEYS {
            assert!(["ward.toml", "ward-rules.toml"].contains(&row.file), "{row:?}");
            assert_ne!(row.key, row.replacement, "{row:?}");
            assert_eq!(row.since.split('.').filter(|part| part.parse::<u32>().is_ok()).count(), 3, "{row:?}");
        }
    }
}
