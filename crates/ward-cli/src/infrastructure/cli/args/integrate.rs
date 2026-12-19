//! `ward integrate`: its options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The arguments of `ward integrate`.
#[derive(Debug, PartialEq, Eq)]
pub struct IntegrateArgs {
    pub directory: Option<PathBuf>,
    pub agent: Option<String>,
    pub remove: bool,
    pub prompt_hook: bool,
}

static INTEGRATE_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--prompt-hook", None),
    flag("--remove", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
];

pub(super) fn integrate_action(rest: &[String], base: usize) -> Action {
    let topic = Topic::Integrate;
    match Scanner::new(INTEGRATE_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) if found.positionals.len() > 1 => Action::Error { message: format!("Unmatched argument at index {}: '{}'", found.positional_at[1], found.positionals[1]), topic },
        Ok(found) => Action::Integrate(IntegrateArgs {
            directory: found.last("--directory").map(PathBuf::from),
            agent: found.positionals.first().cloned(),
            remove: found.has("--remove"),
            prompt_hook: found.has("--prompt-hook"),
        }),
    }
}
