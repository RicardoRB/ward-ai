//! `ward format`: formats the project's source files with the native formatters.

mod evaluator;
mod outcome;
mod service;
mod target_paths;

pub use outcome::{FormatFileOutcome, Verdict};
pub use service::FormatService;
