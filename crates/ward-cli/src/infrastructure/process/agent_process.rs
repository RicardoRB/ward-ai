//! Runs the agent of `ward loop` as a child process with a deadline, and asks Git whether the
//! working tree is clean.

use crate::infrastructure::best_effort::best_effort;
use crate::application::quality_loop::{AgentOutcome, AgentRunner, AgentRunners, WorkingTree};
use crate::domain::process::CommandExecutor;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};
use ward_native_gates::infrastructure::process::launcher;

/// How often a running agent is checked against its deadline.
const POLL: Duration = Duration::from_millis(20);

#[derive(Default)]
pub struct ProcessAgentRunners;

impl AgentRunners for ProcessAgentRunners {
    fn create(&self, root: &Path, command: &[String]) -> Box<dyn AgentRunner> {
        Box::new(ProcessAgent { root: root.to_path_buf(), command: command.to_vec() })
    }
}

struct ProcessAgent {
    root: PathBuf,
    command: Vec<String>,
}

impl AgentRunner for ProcessAgent {
    /// The task is the last argument; nothing goes through a shell. A run that outlives `timeout`
    /// is killed.
    fn run(&self, task: &str, timeout: Duration) -> AgentOutcome {
        let Some((executable, arguments)) = self.command.split_first() else {
            return AgentOutcome::Failed("Agent failed.".to_owned());
        };
        let spawned = Command::new(launcher(Path::new(executable)))
            .args(arguments)
            .arg(task)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            Ok(mut child) => wait(&mut child, timeout),
            Err(error) => {
                log::warn!("event=loop-agent-start-failed kind={:?}", error.kind());
                AgentOutcome::Failed("Agent failed.".to_owned())
            }
        }
    }
}

fn wait(child: &mut Child, timeout: Duration) -> AgentOutcome {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return AgentOutcome::Succeeded,
            Ok(Some(_)) | Err(_) => return AgentOutcome::Failed("Agent failed.".to_owned()),
            Ok(None) if Instant::now() >= deadline => {
                best_effort("agent-kill-failed", child.kill());
                best_effort("agent-wait-failed", child.wait());
                return AgentOutcome::TimedOut;
            }
            Ok(None) => thread::sleep(POLL),
        }
    }
}

/// `git status --porcelain` in the directory; a directory that is not a repository is clean.
pub struct GitWorkingTree {
    executor: Rc<dyn CommandExecutor>,
}

impl GitWorkingTree {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitWorkingTree {
        GitWorkingTree { executor }
    }
}

impl WorkingTree for GitWorkingTree {
    fn is_dirty(&self, root: &Path) -> bool {
        let git = |args: &[&str]| {
            let command: Vec<String> = std::iter::once("git").chain(args.iter().copied()).map(str::to_owned).collect();
            self.executor.execute(&command, root)
        };
        if !git(&["rev-parse", "--is-inside-work-tree"]).succeeded() {
            return false;
        }
        !git(&["status", "--porcelain"]).stdout.trim().is_empty()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn run(command: &[&str], task: &str, timeout: Duration) -> AgentOutcome {
        let command: Vec<String> = command.iter().map(|part| (*part).to_owned()).collect();
        ProcessAgentRunners.create(&std::env::temp_dir(), &command).run(task, timeout)
    }

    fn failed() -> AgentOutcome {
        AgentOutcome::Failed("Agent failed.".to_owned())
    }

    #[test]
    fn an_agent_that_exits_cleanly_succeeded_and_one_that_exits_with_an_error_failed() {
        assert_eq!(run(&["sh", "-c", "exit 0"], "task", Duration::from_secs(30)), AgentOutcome::Succeeded);
        assert_eq!(run(&["sh", "-c", "exit 3"], "task", Duration::from_secs(30)), failed());
    }

    #[test]
    fn the_task_is_the_last_argument_and_never_goes_through_a_shell() {
        let check = "test \"$0\" = 'a; exit 1'";
        assert_eq!(run(&["sh", "-c", check], "a; exit 1", Duration::from_secs(30)), AgentOutcome::Succeeded);
        assert_eq!(run(&["sh", "-c", check], "other", Duration::from_secs(30)), failed());
    }

    #[test]
    fn an_agent_that_is_still_running_before_its_deadline_is_waited_for() {
        assert_eq!(run(&["sh", "-c", "sleep 0.3"], "task", Duration::from_secs(30)), AgentOutcome::Succeeded);
    }

    #[test]
    fn an_agent_that_outlives_its_deadline_is_killed_and_timed_out() {
        let start = Instant::now();
        assert_eq!(run(&["sh", "-c", "exec sleep 30"], "task", Duration::from_millis(100)), AgentOutcome::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn an_empty_command_and_a_missing_executable_failed_without_running() {
        assert_eq!(run(&[], "task", Duration::from_secs(1)), failed());
        assert_eq!(run(&["no-such-agent-xyz"], "task", Duration::from_secs(1)), failed());
    }
}
