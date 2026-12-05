//! Readers of the dependency inventory, one per package manager.

pub mod maven;
pub mod node;
pub mod python;

mod globs;
mod locked;
