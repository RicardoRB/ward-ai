//! Use cases: select gates from `ward.toml`, run them and build the report.

pub mod agent;
pub mod doctor;
pub mod analysis;
pub mod check_service;
mod member_checks;
pub mod command_gate;
pub mod documents;
pub mod format;
pub mod learning;
pub mod gates;
pub mod hotspots;
pub mod init;
pub mod openapi;
pub mod prerequisites;
pub mod prompt_guard;
pub mod run_mode;
pub mod quality_loop;
pub mod rules;
pub mod vulnerabilities;
pub mod runner;
pub mod selection;
pub mod telemetry;
