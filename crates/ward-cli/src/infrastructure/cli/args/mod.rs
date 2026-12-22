//! Command line parsing with the rules of Picocli, which the 0.12.x CLI uses: long options as
//! `--name value` or `--name=value`, short options as `-C dir`, `-Cdir` or `-hV`, repeatable and
//! comma-separated options, and the same messages for a wrong command line. Not copied: Picocli's
//! "Did you mean" suggestions.
//!
//! One file for each command (`check`, `format`, `detect`, `hotspots`, `document`, `init`,
//! `integrate`, `hook`, `looping`, `rules`, `vulnerabilities`) holds its options, its arguments and the
//! conversion of its scan; `scan` holds the scanner they share. This file holds the root: the
//! command names, the help topics, the actions and the dispatch to a command.

mod check;
mod detect;
mod document;
mod format;
mod hook;
mod hotspots;
mod init;
mod integrate;
mod looping;
mod rules;
mod scan;
mod telemetry;
#[cfg(test)]
mod tests;
mod vulnerabilities;

pub use check::{CheckArgs, ScopeFilter};
pub use document::DocumentArgs;
pub use format::FormatArgs;
pub use hook::HookArgs;
pub use hotspots::HotspotsArgs;
pub use init::InitArgs;
pub use integrate::IntegrateArgs;
pub use looping::LoopArgs;
pub use rules::RulesArgs;
pub use telemetry::TelemetryArgs;

use check::check_action;
use detect::{detect_action, doctor_action};
use document::document_action;
use format::format_action;
use hook::hook_action;
use hotspots::hotspots_action;
use init::init_action;
use integrate::integrate_action;
use looping::loop_action;
use rules::rules_action;
use telemetry::telemetry_action;
use std::path::PathBuf;
use vulnerabilities::vulnerabilities_action;
use scan::{Scanner, HELP, ROOT_OPTIONS, VERBOSE, VERSION};

/// The commands of the 0.12.x CLI, in the order of its help.
pub const COMMANDS: [&str; 14] = [
    "detect",
    "init",
    "check",
    "integrate",
    "hook",
    "doctor",
    "hotspots",
    "format",
    "loop",
    "rules",
    "vulnerabilities",
    "sbom",
    "licenses",
    "telemetry",
];

/// The command whose help a message or a request shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Root,
    Init,
    Check,
    Format,
    Detect,
    Doctor,
    Hotspots,
    Sbom,
    Licenses,
    Loop,
    Vulnerabilities,
    VulnerabilitiesUpdate,
    Rules,
    RulesList,
    RulesShow,
    RulesEnable,
    RulesDisable,
    Integrate,
    Hook,
    HookClaudeCode,
    HookNative,
    Telemetry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Sarif,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help(Topic),
    Version,
    /// No command was given: the usage goes to stderr.
    Usage(Topic),
    Error { message: String, topic: Topic },
    Check(CheckArgs),
    Format(FormatArgs),
    Detect(Option<PathBuf>),
    Doctor(Option<PathBuf>),
    Hotspots(HotspotsArgs),
    Init(InitArgs),
    Sbom(DocumentArgs),
    Licenses(DocumentArgs),
    Loop(LoopArgs),
    Rules(RulesArgs),
    /// `ward vulnerabilities update`, with its `--directory`.
    VulnerabilitiesUpdate(Option<PathBuf>),
    Integrate(IntegrateArgs),
    Hook(HookArgs),
    Telemetry(TelemetryArgs),
    /// Nothing is printed and the run exits with the code, as 0.12.x does for `ward hook` alone.
    Silent(i32),
    Other(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub verbose: bool,
    pub action: Action,
}

/// Parses the process arguments. `jobs_default` is `$WARD_JOBS`, converted like `--jobs`.
pub fn parse(args: &[String], jobs_default: Option<&str>) -> Parsed {
    let root = match scan_root(args) {
        Ok(root) => root,
        Err(message) => return Parsed { verbose: false, action: Action::Error { message, topic: Topic::Root } },
    };
    let action = root_action(args, &root, jobs_default);
    Parsed { verbose: args.iter().any(|arg| arg == VERBOSE), action }
}

struct Root {
    help: bool,
    version: bool,
    command: Option<usize>,
}

fn scan_root(args: &[String]) -> Result<Root, String> {
    let mut root = Root { help: false, version: false, command: None };
    for (at, arg) in args.iter().enumerate() {
        if !arg.starts_with('-') || arg == "-" {
            root.command = Some(at);
            break;
        }
        let found = Scanner::new(ROOT_OPTIONS.iter().collect(), std::slice::from_ref(arg), at, false).scan();
        let found = found.map_err(|_| format!("Unknown option: '{arg}'"))?;
        root.help |= found.has(HELP);
        root.version |= found.has(VERSION);
    }
    Ok(root)
}

fn root_action(args: &[String], root: &Root, jobs_default: Option<&str>) -> Action {
    let Some(at) = root.command else {
        return if root.help {
            Action::Help(Topic::Root)
        } else if root.version {
            Action::Version
        } else {
            Action::Usage(Topic::Root)
        };
    };
    if root.help {
        return Action::Help(Topic::Root);
    }
    let name = args[at].as_str();
    if !COMMANDS.contains(&name) {
        return Action::Error { message: format!("Unmatched argument at index {at}: '{name}'"), topic: Topic::Root };
    }
    if root.version {
        return Action::Version;
    }
    command_action(name, &args[at + 1..], at + 1, jobs_default)
}

fn command_action(name: &str, rest: &[String], base: usize, jobs_default: Option<&str>) -> Action {
    match name {
        "check" => check_action(rest, base, jobs_default),
        "format" => format_action(rest, base),
        "detect" => detect_action(rest, base),
        "doctor" => doctor_action(rest, base),
        "hotspots" => hotspots_action(rest, base),
        "init" => init_action(rest, base),
        "sbom" => document_action(rest, base, Topic::Sbom),
        "licenses" => document_action(rest, base, Topic::Licenses),
        "loop" => loop_action(rest, base),
        "vulnerabilities" => vulnerabilities_action(rest, base),
        "rules" => rules_action(rest, base),
        "integrate" => integrate_action(rest, base),
        "hook" => hook_action(rest, base),
        "telemetry" => telemetry_action(rest, base),
        other => Action::Other(other.to_owned()),
    }
}
