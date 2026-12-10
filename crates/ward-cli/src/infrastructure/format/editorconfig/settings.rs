//! Merges the matching sections of the applicable files, later sections and closer files
//! winning, and turns the merged values into the settings of a file. Unknown `ward_` keys are
//! errors; other keys Ward does not use are ignored.

use super::layout::{self, KEYS};
use super::options;
use super::parser::{EditorConfigFile, Section};
use super::values::{Effective, Setting, invalid, number_or, flag};
use crate::domain::config::WardError;
use crate::domain::format::FormatSettings;
use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOption, FormatOptions};

pub(super) const WARD_PREFIX: &str = "ward_";
const WARD_FORMAT: &str = "ward_format";
pub(super) const WARD_MAX_BLANK_LINES: &str = "ward_max_blank_lines";
const NO_BLANK_LINES: i32 = 0;

/// The settings of the file at `relative_path`; `files` are the applicable ones, farthest first.
pub(in crate::infrastructure::format) fn resolve(
    relative_path: &str,
    declared: &[FormatOption],
    files: &[&EditorConfigFile],
) -> Result<FormatSettings, WardError> {
    let language_keys = language_options(declared);
    let mut effective = Effective::new();
    for file in files {
        let within = within_directory(relative_path, &file.directory);
        for section in file.sections.iter().filter(|s| s.pattern.is_match(within)) {
            apply_section(&mut effective, &language_keys, file, section)?;
        }
    }
    let defaults = FormatOptions::defaults(declared);
    let enabled = flag(&effective, WARD_FORMAT, true)?;
    let layout = layout::layout(&effective, &defaults)?;
    number_or(&effective, WARD_MAX_BLANK_LINES, NO_BLANK_LINES, layout::default_max_blank_lines(&defaults))?;
    Ok(FormatSettings { enabled, layout, options: build_options(&effective, declared)? })
}

fn apply_section(
    effective: &mut Effective,
    language_keys: &BTreeMap<String, &FormatOption>,
    file: &EditorConfigFile,
    section: &Section,
) -> Result<(), WardError> {
    for (key, value) in &section.properties {
        if !is_known(key, language_keys) {
            reject_unknown_ward_key(file, section, key)?;
        } else if value.eq_ignore_ascii_case("unset") {
            effective.remove(key);
        } else {
            let stored = if language_keys.contains_key(key) { value.clone() } else { value.to_lowercase() };
            effective.insert(key.clone(), Setting { value: stored, path: file.path(), section: section.header.clone() });
        }
    }
    Ok(())
}

fn is_known(key: &str, language_keys: &BTreeMap<String, &FormatOption>) -> bool {
    language_keys.contains_key(key) || key == WARD_FORMAT || key == WARD_MAX_BLANK_LINES || KEYS.contains(&key)
}

fn reject_unknown_ward_key(file: &EditorConfigFile, section: &Section, key: &str) -> Result<(), WardError> {
    if key.starts_with(WARD_PREFIX) {
        return Err(invalid(&file.path(), &section.header, key, "unknown Ward option"));
    }
    Ok(())
}

fn language_options(declared: &[FormatOption]) -> BTreeMap<String, &FormatOption> {
    declared
        .iter()
        .filter(|option| !options::is_shared(option.key()))
        .map(|option| (format!("{WARD_PREFIX}{}", option.key().replace('-', "_")), option))
        .collect()
}

fn build_options(effective: &Effective, declared: &[FormatOption]) -> Result<FormatOptions, WardError> {
    let mut values = BTreeMap::new();
    for option in declared {
        let key = options::source_key(option.key(), effective);
        let value = match effective.get(&key) {
            None => option.default_value().to_owned(),
            Some(setting) => {
                let text = options::option_value(option, &setting.value);
                if !option.accepts(&text) {
                    return Err(setting.invalid(&key, &options::option_reason(option)));
                }
                text
            }
        };
        values.insert(option.key().to_owned(), value);
    }
    Ok(FormatOptions::new(values))
}

fn within_directory<'a>(relative_path: &'a str, directory: &str) -> &'a str {
    if directory.is_empty() { relative_path } else { &relative_path[directory.len() + 1..] }
}
