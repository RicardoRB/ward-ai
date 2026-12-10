//! `ward format`: formats the project's source files with the native formatters.

mod evaluator;
mod gate;
mod outcome;
mod service;
mod target_paths;

pub use gate::FormatGate;
pub use outcome::{FormatFileOutcome, Verdict};
pub use service::FormatService;
