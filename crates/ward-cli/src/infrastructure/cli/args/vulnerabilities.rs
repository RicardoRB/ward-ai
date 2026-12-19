//! `ward vulnerabilities`: its `update` subcommand.

use super::detect::DETECT_OPTIONS;
use super::scan::{Scanner, HELP, VERBOSE, VERSION};
use super::{Action, Topic};
use std::path::PathBuf;

pub(super) fn vulnerabilities_action(rest: &[String], base: usize) -> Action {
    let words: Vec<(usize, &String)> = rest.iter().enumerate().filter(|(_, word)| word.as_str() != VERBOSE).collect();
    let Some(&(at, name)) = words.first() else {
        return Action::Usage(Topic::Vulnerabilities);
    };
    match name.as_str() {
        "update" => vulnerabilities_update(&rest[at + 1..], base + at + 1),
        other if other.starts_with('-') => Action::Error { message: format!("Unknown option: '{other}'"), topic: Topic::Vulnerabilities },
        other => Action::Error { message: format!("Unmatched argument at index {}: '{other}'", base + at), topic: Topic::Vulnerabilities },
    }
}

fn vulnerabilities_update(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::VulnerabilitiesUpdate },
        Ok(found) if found.has(HELP) => Action::Help(Topic::VulnerabilitiesUpdate),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::VulnerabilitiesUpdate(found.last("--directory").map(PathBuf::from)),
    }
}
