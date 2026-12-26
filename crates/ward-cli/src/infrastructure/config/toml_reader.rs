//! Reads `ward.toml` version 2 into the configuration model.

use crate::domain::config::{
    ConfigurationReader, WardConfiguration, WardError, DEFAULT_MAX_FINDINGS, FILE_NAME, SUPPORTED_VERSION,
};
use crate::infrastructure::config::gate_parser;
use std::fs;
use std::path::Path;
use toml::{Table, Value};
use ward_analysis_engine::application::deprecation::{migrate_with, DeprecatedKey, DEPRECATED_KEYS};

const MIGRATION: &str = " Ward configuration version 2 declares each check as [checks.<name>]; regenerate the file with 'ward init --overwrite'.";

#[derive(Default)]
pub struct TomlConfigurationReader;

impl ConfigurationReader for TomlConfigurationReader {
    fn read(&self, file: &Path) -> Result<WardConfiguration, WardError> {
        if !file.is_file() {
            return Err(WardError::new(format!(
                "Configuration file not found: {}. Run 'ward init' first.",
                file.display()
            )));
        }
        let text = fs::read_to_string(file)
            .map_err(|e| WardError::new(format!("Could not read {}: {e}", file.display())))?;
        parse(&text, file, DEPRECATED_KEYS)
    }
}

fn parse(text: &str, file: &Path, deprecated: &[DeprecatedKey]) -> Result<WardConfiguration, WardError> {
    let mut table: Table = text
        .parse()
        .map_err(|e: toml::de::Error| WardError::new(format!("Invalid TOML in {}: {}", file.display(), ward_analysis_engine::application::toml_error::describe(text, &e))))?;
    migrate_with(deprecated, FILE_NAME, &mut table);
    check_version(&table)?;
    reject_unknown_keys(&table)?;
    let cache = super::cache_parser::parse(&table, file.parent().unwrap_or_else(|| Path::new("")))?;
    Ok(WardConfiguration { checks: parse_checks(&table)?, max_findings: max_findings(&table)?, cache })
}

fn max_findings(table: &Table) -> Result<usize, WardError> {
    match table.get("max-findings") {
        None => Ok(DEFAULT_MAX_FINDINGS),
        Some(Value::Integer(value)) => usize::try_from(*value)
            .ok()
            .filter(|value| i32::try_from(*value).is_ok())
            .ok_or_else(|| WardError::new("'max-findings' must be 0 (no limit) or a positive number")),
        Some(_) => Err(WardError::new("'max-findings' must be an integer")),
    }
}

fn check_version(table: &Table) -> Result<(), WardError> {
    match table.get("version") {
        None => Err(WardError::new(format!("Missing required key 'version' in {FILE_NAME}"))),
        Some(Value::Integer(version)) if *version == SUPPORTED_VERSION => Ok(()),
        Some(Value::Integer(version)) => Err(WardError::new(format!(
            "Unsupported configuration version {version} (supported: {SUPPORTED_VERSION}).{MIGRATION}"
        ))),
        Some(_) => Err(WardError::new("'version' must be an integer")),
    }
}

fn reject_unknown_keys(table: &Table) -> Result<(), WardError> {
    for key in table.keys() {
        match key.as_str() {
            "version" | "checks" | "max-findings" | "cache" => {}
            "profiles" => {
                return Err(WardError::new(
                    "'[profiles]' is no longer supported; declare 'profiles = [...]' under [checks.<name>] instead.",
                ));
            }
            "quality-gates" | "preset" => {
                return Err(WardError::new(format!("'{key}' is no longer supported in {FILE_NAME}.{MIGRATION}")));
            }
            other => return Err(WardError::new(format!("Unknown top-level key '{other}' in {FILE_NAME}."))),
        }
    }
    Ok(())
}

fn parse_checks(table: &Table) -> Result<Vec<crate::domain::config::GateConfiguration>, WardError> {
    let Some(checks) = table.get("checks") else {
        return Ok(Vec::new());
    };
    let Value::Table(checks) = checks else {
        return Err(WardError::new("'checks' must be a table"));
    };
    checks.iter().map(|(name, check)| parse_check(name, check)).collect()
}

fn parse_check(name: &str, check: &Value) -> Result<crate::domain::config::GateConfiguration, WardError> {
    if name.trim().is_empty() {
        return Err(WardError::new("Check names under 'checks' must not be blank."));
    }
    match check {
        Value::Table(gate) => gate_parser::parse(name, gate),
        _ => Err(WardError::new(format!("'checks.{name}' must be a table"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn read(text: &str) -> Result<WardConfiguration, WardError> {
        parse(text, &PathBuf::from("ward.toml"), &[])
    }

    fn error(text: &str) -> String {
        read(text).unwrap_err().to_string()
    }

    #[test]
    fn checks_keep_declaration_order_and_the_default_limit() {
        let configuration = read("version = 2\n[checks.zeta]\ncommand = \"echo z\"\n[checks.alpha]\ncommand = [\"echo\", \"a\"]\n").unwrap();
        let names: Vec<&str> = configuration.checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["zeta", "alpha"]);
        assert_eq!(configuration.max_findings, 50);
        assert_eq!(read("version = 2").unwrap().checks.len(), 0);
    }

    #[test]
    fn max_findings_is_zero_or_positive() {
        assert_eq!(read("version = 2\nmax-findings = 0").unwrap().max_findings, 0);
        assert_eq!(read("version = 2\nmax-findings = 7").unwrap().max_findings, 7);
        assert_eq!(error("version = 2\nmax-findings = -1"), "'max-findings' must be 0 (no limit) or a positive number");
        assert_eq!(error("version = 2\nmax-findings = 9999999999"), "'max-findings' must be 0 (no limit) or a positive number");
        assert_eq!(error("version = 2\nmax-findings = \"x\""), "'max-findings' must be an integer");
    }

    #[test]
    fn the_version_is_required_and_must_be_2() {
        assert_eq!(error(""), "Missing required key 'version' in ward.toml");
        assert_eq!(error("version = \"2\""), "'version' must be an integer");
        assert!(error("version = 1").starts_with("Unsupported configuration version 1 (supported: 2). Ward configuration version 2 declares"));
    }

    #[test]
    fn removed_and_unknown_top_level_keys_are_rejected() {
        assert!(error("version = 2\n[profiles]\nx = 1").starts_with("'[profiles]' is no longer supported"));
        assert!(error("version = 2\npreset = \"x\"").starts_with("'preset' is no longer supported in ward.toml."));
        assert!(error("version = 2\n[quality-gates]").starts_with("'quality-gates' is no longer supported"));
        assert_eq!(error("version = 2\nbogus = 1"), "Unknown top-level key 'bogus' in ward.toml.");
    }

    #[test]
    fn the_cache_table_is_validated() {
        assert!(parse("version = 2\n[cache]\ndirectory = \"shared\"\nmax-size-mib = 10", Path::new("ward.toml"), &[]).is_ok());
        let read = parse("version = 2\n[cache]\ndirectory = \"shared\"\nmax-size-mib = 10\n[checks.a]\nuses = \"ward\"", Path::new("repo/ward.toml"), &[]).expect("parses");
        let cache = &read.cache;
        assert_eq!((cache.base.as_path(), cache.directory.as_deref(), cache.max_size_mib), (Path::new("repo"), Some("shared"), 10));
        assert_eq!(error("version = 2\n[cache]\ndirectory = 1"), "'cache.directory' must be a non-blank string");
        assert_eq!(error("version = 2\n[cache]\nmax-size-mib = -1"), "'cache.max-size-mib' must be 0 (no limit) or a positive number");
        assert_eq!(error("version = 2\n[cache]\nbogus = 1"), "'cache.bogus' is not a key of this table. Supported keys: [directory, max-size-mib]");
    }

    #[test]
    fn a_deprecated_key_is_read_as_its_replacement() {
        let row = DeprecatedKey { file: "ward.toml", table: "", key: "max-results", replacement: "max-findings", since: "0.14.0" };
        let configuration = parse("version = 2\nmax-results = 7\n", Path::new("ward.toml"), &[row]).expect("the old key still parses");
        assert_eq!(configuration.max_findings, 7);
        assert_eq!(error("version = 2\nmax-results = 7"), "Unknown top-level key 'max-results' in ward.toml.");
    }

    #[test]
    fn checks_must_be_tables() {
        assert_eq!(error("version = 2\nchecks = 1"), "'checks' must be a table");
        assert_eq!(error("version = 2\n[checks]\nx = 1"), "'checks.x' must be a table");
        assert_eq!(error("version = 2\n[checks.\"\"]\ncommand = \"x\""), "Check names under 'checks' must not be blank.");
    }

    #[test]
    fn invalid_toml_names_the_file() {
        assert_eq!(error("version = "), "Invalid TOML in ward.toml: Unexpected end of input, expected a value (line 1, column 11)");
    }

    #[test]
    fn a_missing_file_asks_for_init_and_a_directory_is_not_a_file() {
        let reader = TomlConfigurationReader;
        let dir = std::env::temp_dir();
        let error = reader.read(&dir.join("ward-cli-missing-ward.toml")).unwrap_err().to_string();
        assert!(error.starts_with("Configuration file not found: ") && error.ends_with(". Run 'ward init' first."));
        assert!(reader.read(&dir).is_err());
    }

    #[test]
    fn an_existing_file_is_read() {
        let dir = std::env::temp_dir().join(format!("ward-cli-reader-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ward.toml"), "version = 2\n[checks.a]\ncommand = \"x\"\n").unwrap();
        let configuration = TomlConfigurationReader.read(&dir.join("ward.toml")).unwrap();
        assert_eq!(configuration.checks.len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
