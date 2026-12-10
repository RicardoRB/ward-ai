//! `ward loop`: bounded attempts of an external agent, each followed by the quality checks.

use super::check_service::{CheckRunOptions, CheckService};
use super::runner::NoProgress;
use crate::domain::gate::{CheckReport, GateResult};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How one run of the agent ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentOutcome {
    Succeeded,
    /// The agent exited with an error or could not start; the text says why.
    Failed(String),
    TimedOut,
}

/// An external agent that gets a task as its last argument.
pub trait AgentRunner {
    fn run(&self, task: &str, timeout: Duration) -> AgentOutcome;
}

/// Creates the runner of an agent command in a directory.
pub trait AgentRunners {
    fn create(&self, root: &Path, command: &[String]) -> Box<dyn AgentRunner>;
}

/// Tells whether the working tree has changes nobody committed.
pub trait WorkingTree {
    fn is_dirty(&self, root: &Path) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopState {
    Passed,
    MaxIterationsReached,
    Timeout,
    AgentError,
    GateError,
}

impl LoopState {
    pub fn name(self) -> &'static str {
        match self {
            LoopState::Passed => "PASSED",
            LoopState::MaxIterationsReached => "MAX_ITERATIONS_REACHED",
            LoopState::Timeout => "TIMEOUT",
            LoopState::AgentError => "AGENT_ERROR",
            LoopState::GateError => "GATE_ERROR",
        }
    }
}

pub struct LoopRequest {
    pub root: PathBuf,
    pub agent_command: Vec<String>,
    pub task: String,
    pub max_iterations: u32,
    pub timeout: Duration,
    pub allow_dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopResult {
    pub state: LoopState,
    pub iterations: u32,
    pub message: String,
}

impl LoopResult {
    fn new(state: LoopState, iterations: u32, message: &str) -> LoopResult {
        LoopResult { state, iterations, message: message.to_owned() }
    }
}

pub struct QualityLoop {
    agents: Box<dyn AgentRunners>,
    tree: Box<dyn WorkingTree>,
}

impl QualityLoop {
    pub fn new(agents: Box<dyn AgentRunners>, tree: Box<dyn WorkingTree>) -> QualityLoop {
        QualityLoop { agents, tree }
    }

    pub fn run(&self, checks: &CheckService, request: &LoopRequest) -> LoopResult {
        let agent = self.agents.create(&request.root, &request.agent_command);
        if self.tree.is_dirty(&request.root) && !request.allow_dirty {
            log::info!("event=loop-terminal status=dirty-working-tree");
            return LoopResult::new(LoopState::GateError, 0, "Refusing to start with a dirty working tree.");
        }
        let mut feedback = request.task.clone();
        for iteration in 1..=request.max_iterations {
            log::info!("event=loop-iteration-start iteration={iteration}");
            match self.iterate(agent.as_ref(), checks, request, &feedback, iteration) {
                Step::Done(result) => {
                    log::info!("event=loop-terminal iteration={iteration} status={}", result.state.name());
                    return result;
                }
                Step::Retry(report) => feedback = feedback_of(&report),
            }
        }
        log::info!("event=loop-terminal status=max-iterations");
        LoopResult::new(LoopState::MaxIterationsReached, request.max_iterations, "Maximum iterations reached.")
    }

    fn iterate(&self, agent: &dyn AgentRunner, checks: &CheckService, request: &LoopRequest, task: &str, iteration: u32) -> Step {
        match agent.run(task, request.timeout) {
            AgentOutcome::TimedOut => return Step::Done(LoopResult::new(LoopState::Timeout, iteration, "Agent timeout.")),
            AgentOutcome::Failed(summary) => return Step::Done(LoopResult::new(LoopState::AgentError, iteration, &summary)),
            AgentOutcome::Succeeded => {}
        }
        match checks.check(&request.root, &CheckRunOptions::default(), &mut NoProgress) {
            Err(error) => Step::Done(LoopResult::new(LoopState::GateError, iteration, &error.0)),
            Ok(report) if report.passed() => Step::Done(LoopResult::new(LoopState::Passed, iteration, "All quality gates passed.")),
            Ok(report) => Step::Retry(report),
        }
    }
}

enum Step {
    Done(LoopResult),
    Retry(CheckReport),
}

/// What the agent is told after a failed check: every gate that did not pass, with its output.
fn feedback_of(report: &CheckReport) -> String {
    report.results.iter().filter(|result| !result.passed()).map(gate_feedback).collect()
}

fn gate_feedback(result: &GateResult) -> String {
    format!("gate={} status={} output={}{}\n", result.name, result.status.name(), result.stdout, result.stderr)
}
