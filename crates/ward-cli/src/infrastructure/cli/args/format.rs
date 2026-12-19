//! `ward format`: its options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The arguments of `ward format`; the output format is checked when the command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatArgs {
    pub directory: Option<PathBuf>,
    pub check: bool,
    pub format: String,
    pub paths: Vec<PathBuf>,
}

static FORMAT_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--check", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--format", None, "<format>", Convert::Text),
];

pub(super) fn format_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(FORMAT_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => Action::Error { message, topic: Topic::Format },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Format),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Format(FormatArgs {
            directory: found.last("--directory").map(PathBuf::from),
            check: found.has("--check"),
            format: found.last("--format").unwrap_or("text").to_owned(),
            paths: found.positionals.iter().map(PathBuf::from).collect(),
        }),
    }
}
