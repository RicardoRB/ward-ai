//! The INI syntax of an `.editorconfig` file. Lines Ward does not understand are skipped.

use super::glob;
use crate::domain::config::WardError;
use regex::Regex;
use std::collections::BTreeMap;

/// The file name Ward reads.
pub(in crate::infrastructure::format) const FILE_NAME: &str = ".editorconfig";

/// One `[glob]` section.
#[derive(Debug)]
pub(in crate::infrastructure::format) struct Section {
    pub(super) header: String,
    pub(super) pattern: Regex,
    pub(super) properties: BTreeMap<String, String>,
}

/// One parsed `.editorconfig` file.
#[derive(Debug)]
pub(in crate::infrastructure::format) struct EditorConfigFile {
    /// The folder of the file relative to the project root, empty for the root.
    pub(super) directory: String,
    pub(in crate::infrastructure::format) root: bool,
    pub(super) sections: Vec<Section>,
}

impl EditorConfigFile {
    /// The path of the file relative to the project root, for messages.
    pub(super) fn path(&self) -> String {
        if self.directory.is_empty() {
            FILE_NAME.to_owned()
        } else {
            format!("{}/{FILE_NAME}", self.directory)
        }
    }
}

/// Parses the text of one file held in `directory` (relative to the project root).
pub(in crate::infrastructure::format) fn parse(directory: &str, text: &str) -> Result<EditorConfigFile, WardError> {
    let mut root = false;
    let mut sections: Vec<Section> = Vec::new();
    for raw in text.split(is_line_break) {
        let line = raw.trim();
        if is_header(line) {
            sections.push(section(&line[1..line.len() - 1])?);
        } else if is_property(line) {
            match sections.last_mut() {
                None => root = root || is_root_setting(line),
                Some(last) => {
                    last.properties.insert(key_of(line), value_of(line));
                }
            }
        }
    }
    Ok(EditorConfigFile { directory: directory.to_owned(), root, sections })
}

fn section(header: &str) -> Result<Section, WardError> {
    Ok(Section { header: header.to_owned(), pattern: glob::compile(header)?, properties: BTreeMap::new() })
}

fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_header(line: &str) -> bool {
    line.len() >= 2 && line.starts_with('[') && line.ends_with(']')
}

fn is_property(line: &str) -> bool {
    !line.starts_with('#') && !line.starts_with(';') && line.find('=').is_some_and(|at| at > 0)
}

fn is_root_setting(line: &str) -> bool {
    key_of(line) == "root" && value_of(line).eq_ignore_ascii_case("true")
}

fn key_of(line: &str) -> String {
    line[..line.find('=').unwrap_or(0)].trim().to_lowercase()
}

fn value_of(line: &str) -> String {
    line[line.find('=').map_or(0, |at| at + 1)..].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_keys_and_the_root_flag_are_read() {
        let file = parse("sub", "# c\nroot = TRUE\n[*.py]\nIndent_Size = 2\n; x\nnoequals\n=bad\n[a]\nk=v\n").unwrap();
        assert!(file.root);
        assert_eq!(file.path(), "sub/.editorconfig");
        assert_eq!(file.sections.len(), 2);
        assert_eq!(file.sections[0].header, "*.py");
        assert_eq!(file.sections[0].properties.get("indent_size").map(String::as_str), Some("2"));
        assert_eq!(file.sections[1].properties.len(), 1);
    }

    #[test]
    fn a_file_without_root_or_sections_is_empty() {
        let file = parse("", "root = false\n[").unwrap();
        assert!(!file.root && file.sections.is_empty());
        assert_eq!(file.path(), ".editorconfig");
    }

    #[test]
    fn line_breaks_of_every_kind_split_lines() {
        let file = parse("", "[*]\r\na=1\rb=2\u{2028}c=3").unwrap();
        assert_eq!(file.sections[0].properties.len(), 3);
    }

    #[test]
    fn root_in_a_section_is_not_the_root_flag() {
        assert!(!parse("", "[*]\nroot=true\n").unwrap().root);
    }
}
