//! `ward loop`: runs the agent and the checks until they pass or a limit is reached.

use super::args::LoopArgs;
use super::check_command::{Environment, Services};
use super::emit;
use crate::application::quality_loop::{LoopRequest, LoopState};
use crate::domain::command_line;
use crate::domain::paths;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const OK: i32 = 0;
const FAILED: i32 = 1;
const ERROR: i32 = 2;

pub fn run(args: &LoopArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let agent_command = match command_line::tokenize(&args.agent_command) {
        Ok(command) => command,
        Err(error) => {
            emit(err, &format!("ward: {}\n", error.0));
            return ERROR;
        }
    };
    let root = paths::normalize(&env.directory.join(args.directory.as_deref().unwrap_or_else(|| Path::new("."))));
    let request = LoopRequest {
        root,
        agent_command,
        task: args.task.clone(),
        max_iterations: u32::try_from(args.max_iterations).unwrap_or(0),
        timeout: Duration::from_secs(u64::try_from(args.timeout_seconds).unwrap_or(0)),
        allow_dirty: args.allow_dirty,
    };
    let result = services.quality_loop.run(&services.check, &request);
    emit(out, &format!("{} after {} iteration(s): {}\n", result.state.name(), result.iterations, result.message));
    if result.state == LoopState::Passed { OK } else { FAILED }
}
