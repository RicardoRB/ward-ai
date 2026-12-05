//! Data flow over control-flow graphs: reaching definitions.

mod reaching;
pub mod taint;

pub use reaching::{AccessSite, ReachingDefinitions};
