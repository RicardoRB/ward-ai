//! The ports of `ward format` to the files of a project.

use super::settings::FormatSettings;
use crate::domain::config::WardError;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::FormatOption;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// One file to format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatTarget {
    /// The path relative to the project root, with `/` separators.
    pub relative_path: String,
    pub language: AnalysisLanguage,
    pub settings: FormatSettings,
}

/// The files of a project that a run may format.
pub trait FormatTargets {
    /// The files of the formatters in `declared`, with their settings, sorted by path.
    ///
    /// # Errors
    /// Fails when a setting is invalid or the project cannot be listed.
    fn select(&self, root: &Path, declared: &BTreeMap<AnalysisLanguage, Vec<FormatOption>>) -> Result<Vec<FormatTarget>, WardError>;

    /// The project root for a working directory: the nearest folder with a `ward.toml`, else with a
    /// `.git`, else the directory itself.
    fn project_root(&self, start: &Path) -> PathBuf;
}

/// The files the project asks `ward format` to leave alone.
pub trait FormatExclusions {
    /// `targets` without the files of the project's `[exclude] paths` list.
    ///
    /// # Errors
    /// Fails when the list is not valid, naming the file and the key.
    fn retain(&self, root: &Path, targets: Vec<FormatTarget>) -> Result<Vec<FormatTarget>, WardError>;
}

/// A file as read: its text without the byte order mark, and what the text lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceText {
    pub text: String,
    pub byte_order_mark: bool,
    pub symbolic_link: bool,
}

/// Reads a source file.
pub trait SourceReader {
    /// # Errors
    /// Fails when the file cannot be read or is not UTF-8.
    fn read(&self, file: &Path) -> Result<SourceText, WardError>;
}

/// Writes a source file.
pub trait SourceSink {
    /// # Errors
    /// Fails when the file is a symbolic link or cannot be written.
    fn persist(&self, file: &Path, text: &str, byte_order_mark: bool) -> Result<(), WardError>;
}
