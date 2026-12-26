//! `ward loop`: its options and arguments.

use super::scan::{Found, Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The defaults of `ward loop`.
const DEFAULT_ITERATIONS: i32 = 3;
const DEFAULT_TIMEOUT_SECONDS: i32 = 300;

#[derive(Debug, PartialEq, Eq)]
pub struct LoopArgs {
    pub directory: Option<PathBuf>,
    pub task: String,
    pub agent_command: String,
    pub max_iterations: i32,
    pub timeout_seconds: i32,
    pub allow_dirty: bool,
}

static LOOP_OPTIONS: [Opt; 8] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--allow-dirty", None),
    one("--agent-command", None, "<agentCommand>", Convert::Text),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--max-iterations", None, "<maxIterations>", Convert::Int),
    one("--timeout-seconds", None, "<timeoutSeconds>", Convert::Int),
];

pub(super) fn loop_action(rest: &[String], base: usize) -> Action {
    let error = |message: String| Action::Error { message, topic: Topic::Loop };
    match Scanner::new(LOOP_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => error(message),
        Ok(found) if found.has(HELP) => Action::Help(Topic::Loop),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => match loop_args(&found) {
            Ok(args) => Action::Loop(args),
            Err(message) => error(message),
        },
    }
}

fn loop_args(found: &Found) -> Result<LoopArgs, String> {
    let Some(task) = found.positionals.first() else {
        return Err("Missing required parameter: '<task>'".to_owned());
    };
    if let Some(at) = found.positional_at.get(1) {
        return Err(format!("Unmatched argument at index {at}: '{}'", found.positionals[1]));
    }
    let agent_command = found.last("--agent-command").ok_or("Missing required option: '--agent-command=<agentCommand>'")?;
    let number = |name: &str, default: i32| found.last(name).and_then(|value| value.parse().ok()).unwrap_or(default);
    Ok(LoopArgs {
        directory: found.last("--directory").map(PathBuf::from),
        task: task.clone(),
        agent_command: agent_command.to_owned(),
        max_iterations: number("--max-iterations", DEFAULT_ITERATIONS),
        timeout_seconds: number("--timeout-seconds", DEFAULT_TIMEOUT_SECONDS),
        allow_dirty: found.has("--allow-dirty"),
    })
}
