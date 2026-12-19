//! `ward hotspots`: its options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The arguments of `ward hotspots`; the period and the format are checked when it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotsArgs {
    pub directory: Option<PathBuf>,
    pub since: Option<String>,
    pub top: Option<i32>,
    pub format: String,
}

static HOTSPOTS_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--since", None, "<period>", Convert::Text),
    one("--top", None, "<n>", Convert::Int),
];

static HOTSPOTS_FORMAT: Opt = one("--format", None, "<format>", Convert::Text);

pub(super) fn hotspots_action(rest: &[String], base: usize) -> Action {
    let options: Vec<&Opt> = HOTSPOTS_OPTIONS.iter().chain(std::iter::once(&HOTSPOTS_FORMAT)).collect();
    match Scanner::new(options, rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Hotspots },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Hotspots),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Hotspots(HotspotsArgs {
            directory: found.last("--directory").map(PathBuf::from),
            since: found.last("--since").map(str::to_owned),
            top: found.last("--top").and_then(|value| value.parse().ok()),
            format: found.last("--format").unwrap_or("text").to_owned(),
        }),
    }
}
