//! Infrastructure layer: the command line adapter and the adapters that implement domain ports.

pub mod agent;
pub mod doctor;
pub mod analysis;
pub mod best_effort;
pub mod cli;
pub mod config;
pub mod format;
pub mod hotspots;
pub mod init;
pub mod installation;
pub mod learning;
pub mod openapi;
pub mod process;
pub mod project;
pub mod report;
pub mod telemetry;

mod bootstrap;

pub use bootstrap::run_process;
