//! The command line adapter: arguments in, reports out. It uses the application services and
//! ports it is given and starts no process and reads no file itself.

mod args;
pub(super) mod check_command;
mod format_command;
mod help;
mod hook_command;
mod integrate_command;
mod detect_command;
mod doctor_command;
mod hotspots_command;
mod init_command;
mod init_wizard;
mod multi_select_menu;
mod document_command;
mod json;
pub mod logging;
mod loop_command;
mod rules_command;
mod sarif;
mod telemetry_command;
mod text;
mod update_notice;
mod vulnerabilities_command;

pub use args::{parse, Action, CheckArgs, DocumentArgs, Format, FormatArgs, HotspotsArgs, Parsed, TelemetryArgs, Topic, COMMANDS};
pub use check_command::{run, Environment, Services};
pub use doctor_command::DoctorServices;
pub use integrate_command::AgentServices;

use std::io::Write;

/// Writes `text` to a stream of the process. A stream that cannot be written (a closed pipe)
/// has no reader left to tell, so the error is dropped, as `System.out` does in the Java CLI.
pub(crate) fn emit(stream: &mut dyn Write, text: &str) {
    stream.write_all(text.as_bytes()).unwrap_or_default();
    stream.flush().unwrap_or_default();
}
