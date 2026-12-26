//! The commands that take only a directory: `ward detect` and `ward doctor`.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

pub(super) static DETECT_OPTIONS: [Opt; 4] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
];

pub(super) fn detect_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Detect },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Detect),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Detect(found.last("--directory").map(PathBuf::from)),
    }
}

pub(super) fn doctor_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Doctor },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Doctor),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) => Action::Doctor(found.last("--directory").map(PathBuf::from)),
    }
}
