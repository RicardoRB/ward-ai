//! `ward telemetry`: its subcommands.

use super::scan::{flag, Opt, Scanner, HELP, VERBOSE, VERSION};
use super::{Action, Topic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelemetryArgs {
    Status,
    On,
    Off,
    /// Sends the event on the input; the other commands start it, and the help leaves it out.
    Send,
}

static TELEMETRY_OPTIONS: [Opt; 3] = [flag(HELP, Some('h')), flag(VERSION, Some('V')), flag(VERBOSE, None)];

pub(super) fn telemetry_action(rest: &[String], base: usize) -> Action {
    let words: Vec<(usize, &String)> = rest.iter().enumerate().filter(|(_, word)| word.as_str() != VERBOSE).collect();
    let Some(&(at, name)) = words.first() else {
        return Action::Usage(Topic::Telemetry);
    };
    let command = match name.as_str() {
        "status" => TelemetryArgs::Status,
        "on" => TelemetryArgs::On,
        "off" => TelemetryArgs::Off,
        "send" => TelemetryArgs::Send,
        "-h" | "--help" => return Action::Help(Topic::Telemetry),
        other if other.starts_with('-') => return Action::Error { message: format!("Unknown option: '{other}'"), topic: Topic::Telemetry },
        other => return Action::Error { message: format!("Unmatched argument at index {}: '{other}'", base + at), topic: Topic::Telemetry },
    };
    subcommand(command, &rest[at + 1..], base + at + 1)
}

fn subcommand(command: TelemetryArgs, rest: &[String], base: usize) -> Action {
    match Scanner::new(TELEMETRY_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Telemetry },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Telemetry),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(_) => Action::Telemetry(command),
    }
}
