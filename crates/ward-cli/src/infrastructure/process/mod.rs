//! Running commands without a shell.

mod agent_process;
mod hook_io;
mod process_executor;

pub use agent_process::{GitWorkingTree, ProcessAgentRunners};
pub use hook_io::{GitProjectChanges, ProcessConsole};
pub use process_executor::ProcessCommandExecutor;
