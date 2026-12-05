//! `ward integrate`: installs, refreshes or removes one coding-agent integration.

use super::args::IntegrateArgs;
use super::check_command::{Environment, Services};
use super::emit;
use crate::application::agent::{Console, HookScope, IntegrationService};
use crate::application::init::prompt_hook::PromptHookConfiguration;
use crate::application::learning::LearningService;
use crate::domain::agent::{IntegrationRequest, IntegrationStatus, AGENTS, PROMPT_HOOK_IDS};
use crate::domain::paths;
use std::io::Write;
use std::path::{Path, PathBuf};

const OK: i32 = 0;
const ERROR: i32 = 2;

/// The use cases of `ward integrate` and `ward hook`.
pub struct AgentServices {
    pub integrations: IntegrationService,
    pub prompt_tables: PromptHookConfiguration,
    pub scope: HookScope,
    pub learning: LearningService,
    pub console: Box<dyn Console>,
}

/// The directory a command runs in: `-C` against the process directory.
pub fn directory(env: &Environment, option: Option<&Path>) -> PathBuf {
    paths::normalize(&env.directory.join(option.unwrap_or_else(|| Path::new("."))))
}

pub fn run(args: &IntegrateArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let agents = &services.agents;
    let directory = directory(env, args.directory.as_deref());
    let agent = match args.agent.clone().filter(|agent| !agent.trim().is_empty()) {
        Some(agent) => agent,
        None => match select(agents.console.as_ref(), out) {
            Ok(agent) => agent,
            Err(message) => return fail(err, &message),
        },
    };
    let base = if args.remove { IntegrationRequest::removal() } else { IntegrationRequest::install() };
    let request = IntegrationRequest { prompt_hook: args.prompt_hook, ..base };
    let result = match agents.integrations.integrate(&agent, &directory, &request) {
        Ok(result) => result,
        Err(error) => return fail(err, &error.to_string()),
    };
    let mut text = format!("{}: {}\n", result.status.name(), result.message);
    if !result.capabilities.is_empty() {
        let mut names: Vec<&str> = result.capabilities.iter().map(|capability| capability.name()).collect();
        names.sort_unstable();
        text.push_str(&format!("Capabilities: [{}]\n", names.join(", ")));
    }
    result.changed.iter().for_each(|file| text.push_str(&format!("{file}\n")));
    emit(out, &text);
    let conflict = result.status == IntegrationStatus::Conflict;
    if args.prompt_hook && !args.remove && !conflict {
        if !PROMPT_HOOK_IDS.contains(&agent.as_str()) {
            emit(out, &format!("Prompt hook is not supported for {agent}; none was installed.\n"));
        } else {
            match agents.prompt_tables.enable(&directory) {
                Ok(Some(line)) => emit(out, &format!("{line}\n")),
                Ok(None) => {}
                Err(message) => return fail(err, &message),
            }
        }
    }
    if conflict { ERROR } else { OK }
}

fn fail(err: &mut dyn Write, message: &str) -> i32 {
    emit(err, &format!("ward: {message}\n"));
    ERROR
}

fn select(console: &dyn Console, out: &mut dyn Write) -> Result<String, String> {
    let mut menu = String::from("Select an agent integration:\n");
    for (index, (id, _)) in AGENTS.iter().enumerate() {
        menu.push_str(&format!("{}) {id}\n", index + 1));
    }
    menu.push_str(&format!("Choose an agent [1-{}]: ", AGENTS.len()));
    emit(out, &menu);
    let selection = console.read_line().ok_or("No agent selected. Pass an agent argument or choose one interactively.")?;
    let invalid = || format!("Invalid agent selection '{selection}'. Choose a number from 1 to {}.", AGENTS.len());
    let number: i64 = selection.trim().parse().map_err(|_| invalid())?;
    let index = usize::try_from(number).ok().filter(|n| (1..=AGENTS.len()).contains(n)).ok_or_else(invalid)?;
    Ok(AGENTS[index - 1].0.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Lines(RefCell<Vec<String>>);

    impl Console for Lines {
        fn read_line(&self) -> Option<String> {
            self.0.borrow_mut().pop()
        }
        fn read_payload(&self, _: usize) -> Vec<u8> {
            Vec::new()
        }
        fn interactive(&self) -> bool {
            true
        }
    }

    #[test]
    fn selects_an_agent_by_number() {
        let mut out = Vec::new();
        assert_eq!(select(&Lines(RefCell::new(vec![" 2 ".to_owned()])), &mut out).unwrap(), "claude-code");
        let menu = String::from_utf8(out).unwrap();
        assert!(menu.starts_with("Select an agent integration:\n1) opencode\n2) claude-code\n") && menu.ends_with("11) junie\nChoose an agent [1-11]: "));
        let mut out = Vec::new();
        assert_eq!(select(&Lines(RefCell::new(vec!["x".to_owned()])), &mut out).unwrap_err(), "Invalid agent selection 'x'. Choose a number from 1 to 11.");
        assert_eq!(select(&Lines(RefCell::new(vec!["12".to_owned()])), &mut out).unwrap_err(), "Invalid agent selection '12'. Choose a number from 1 to 11.");
        assert!(select(&Lines(RefCell::new(Vec::new())), &mut out).unwrap_err().starts_with("No agent selected."));
    }
}
