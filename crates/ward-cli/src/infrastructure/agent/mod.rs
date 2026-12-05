//! The agent integrations: the files each coding agent reads to run Ward after edits and at the
//! end of a turn, and the parsing of the hook events those agents send.

mod artifacts;
mod claude;
mod harnesses;
mod native;
mod opencode;
mod pretty;

use crate::application::agent::AgentIntegration;
use harnesses::{Amp, Cline, Codex, Copilot, Cursor, FactoryDroid, Gemini, Junie, Windsurf};
use native::Native;

/// Every supported integration, in menu order.
pub fn integrations() -> Vec<Box<dyn AgentIntegration>> {
    vec![
        Box::new(opencode::OpenCode),
        Box::new(claude::ClaudeCode),
        Box::new(Native(Codex)),
        Box::new(Native(Cursor)),
        Box::new(Native(Copilot)),
        Box::new(Native(Gemini)),
        Box::new(Native(Windsurf)),
        Box::new(Native(Cline)),
        Box::new(Native(FactoryDroid)),
        Box::new(Native(Amp)),
        Box::new(Native(Junie)),
    ]
}
